//! The validated model: every unit with its exact scale, the scale markers,
//! the dimension rules and the scale multiplication table.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use proc_macro2::Span;
use quote::{ToTokens, format_ident};
use syn::{Attribute, Ident};

use crate::parse::{Input, Op};
use crate::rational::{Rational, eval};

/// Exponents are capped so that `Exp` sums always fit in an `i8`.
const MAX_EXP: i32 = 30;

pub struct Quantity {
    pub attrs: Vec<Attribute>,
    pub name: Ident,
    pub units: Vec<usize>,
    /// The unit with scale `Exp<0>`, if declared.
    pub base: Option<usize>,
    /// Relations this quantity takes part in, as display text.
    pub relations: Vec<String>,
}

pub struct Unit {
    /// Full name of the unit.
    pub name: Ident,
    /// Unprefixed unit name (e.g., `Volts` for `Millivolts`).
    pub base: Ident,
    pub symbol: String,
    pub quantity: usize,
    pub factor: Rational,
    pub offset: Rational,
    /// The user's definition, for docs (only for affine units).
    pub def_text: Option<String>,
    pub attrs: Vec<Attribute>,
    pub scale: ScaleRef,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub enum ScaleRef {
    /// Exactly `10^E`, no offset.
    Exp(i8),
    /// Index into `Model::markers`.
    Marker(usize),
}

/// A scale that isn't a power of ten. Units of any quantity that share a
/// factor and offset share a marker (`Hours`, `AmpHours`: 3600).
pub struct Marker {
    pub name: Ident,
    pub factor: Rational,
    pub offset: Rational,
    pub units: Vec<usize>,
}

/// `lhs op rhs` has dimension `out`; `None` is the dimensionless `Scalar`.
pub struct DimRule {
    pub op: Op,
    pub lhs: usize,
    pub rhs: usize,
    pub out: Option<usize>,
}

/// `lhs op rhs` has scale `out`.
pub struct ScaleRow {
    pub op: Op,
    pub lhs: ScaleRef,
    pub rhs: ScaleRef,
    pub out: ScaleRef,
}

pub struct Model {
    pub quantities: Vec<Quantity>,
    pub units: Vec<Unit>,
    pub markers: Vec<Marker>,
    pub dim_rules: Vec<DimRule>,
    pub scale_rows: Vec<ScaleRow>,
    /// Every scale an operand can have: the units' scales and `Exp<0>` (`f32`).
    pub operand_scales: Vec<ScaleRef>,
}

fn error(span: Span, msg: impl std::fmt::Display) -> syn::Error {
    syn::Error::new(span, msg)
}

fn lower_first(s: &str) -> String {
    let mut chars = s.chars();
    chars
        .next()
        .map(|c| c.to_lowercase().chain(chars).collect())
        .unwrap_or_default()
}

pub fn op_symbol(op: Op) -> &'static str {
    match op {
        Op::Mul => "⋅",
        Op::Div => "/",
    }
}

impl Model {
    pub fn scale_value(&self, s: ScaleRef) -> (Rational, Rational) {
        match s {
            ScaleRef::Exp(e) => (Rational::pow10(e.into()).unwrap_or(Rational::ONE), Rational::ZERO),
            ScaleRef::Marker(i) => (self.markers[i].factor, self.markers[i].offset),
        }
    }

    pub fn build(input: Input) -> syn::Result<Model> {
        let mut model = Model {
            quantities: Vec::new(),
            units: Vec::new(),
            markers: Vec::new(),
            dim_rules: Vec::new(),
            scale_rows: Vec::new(),
            operand_scales: Vec::new(),
        };
        let mut quantity_index: HashMap<String, usize> = HashMap::new();
        let mut unit_names: HashMap<String, ()> = HashMap::new();
        let mut marker_index: HashMap<(Rational, Rational), usize> = HashMap::new();
        let mut scale_owner: HashMap<(usize, ScaleRef), usize> = HashMap::new();

        for decl in input.quantities {
            let qi = model.quantities.len();
            let qname = decl.name.to_string();
            if qname == "Scalar" {
                return Err(error(
                    decl.name.span(),
                    "`Scalar` is reserved for plain `f32`",
                ));
            }
            if quantity_index.insert(qname.clone(), qi).is_some() {
                return Err(error(
                    decl.name.span(),
                    format!("quantity `{qname}` is declared twice"),
                ));
            }
            model.quantities.push(Quantity {
                attrs: decl.attrs,
                name: decl.name,
                units: Vec::new(),
                base: None,
                relations: Vec::new(),
            });

            for unit in decl.units {
                let (factor, offset, def_text) = match &unit.def {
                    None => (Rational::ONE, Rational::ZERO, None),
                    Some(expr) => {
                        let affine = eval(expr)?;
                        if affine.a.num <= 0 {
                            return Err(syn::Error::new_spanned(
                                expr,
                                "the factor of `x` must be positive",
                            ));
                        }
                        let text =
                            (!affine.b.is_zero()).then(|| expr.to_token_stream().to_string());
                        (affine.a, affine.b, text)
                    }
                };

                // The user's definition text only describes the declared unit;
                // prefixed variants are documented from their factor and offset.
                let mut variants = vec![(
                    unit.name.clone(),
                    unit.symbol.value(),
                    factor,
                    unit.attrs,
                    def_text,
                )];
                for (word, prefix) in &unit.prefixes {
                    // A prefix scales the stored value only: m°C is °C × 1000, so
                    // SI value = x × 10⁻³ + 273.15. The offset stays as declared.
                    let factor = Rational::pow10(prefix.exp.into())
                        .and_then(|p| factor.mul(p))
                        .ok_or_else(|| error(word.span(), "prefixed factor overflows"))?;
                    let name = format_ident!(
                        "{}{}",
                        prefix.name,
                        lower_first(&unit.name.to_string()),
                        span = unit.name.span()
                    );
                    variants.push((
                        name,
                        format!("{}{}", prefix.symbol, unit.symbol.value()),
                        factor,
                        Vec::new(),
                        None,
                    ));
                }

                for (name, symbol, factor, attrs, def_text) in variants {
                    if unit_names.insert(name.to_string(), ()).is_some() {
                        return Err(error(
                            name.span(),
                            format!("unit `{name}` is declared twice"),
                        ));
                    }
                    let scale = match (offset.is_zero(), factor.pow10_exponent()) {
                        (true, Some(e)) => {
                            if e.abs() > MAX_EXP {
                                return Err(error(
                                    name.span(),
                                    format!(
                                        "`{name}` is 10^{e}; scales beyond 10^±{MAX_EXP} aren't supported"
                                    ),
                                ));
                            }
                            ScaleRef::Exp(i8::try_from(e).unwrap_or_default())
                        }
                        _ => {
                            let ui = model.units.len();
                            let index =
                                *marker_index.entry((factor, offset)).or_insert_with(|| {
                                    model.markers.push(Marker {
                                        name: format_ident!("{}Scale", name),
                                        factor,
                                        offset,
                                        units: Vec::new(),
                                    });
                                    model.markers.len() - 1
                                });
                            model.markers[index].units.push(ui);
                            ScaleRef::Marker(index)
                        }
                    };

                    let ui = model.units.len();
                    if let Some(&other) = scale_owner.get(&(qi, scale)) {
                        return Err(error(
                            name.span(),
                            format!(
                                "`{name}` has the same scale as `{}`; each unit of a quantity needs its own scale",
                                model.units[other].name
                            ),
                        ));
                    }
                    scale_owner.insert((qi, scale), ui);
                    if scale == ScaleRef::Exp(0) {
                        model.quantities[qi].base = Some(ui);
                    }
                    model.quantities[qi].units.push(ui);
                    model.units.push(Unit {
                        name,
                        base: unit.name.clone(),
                        symbol,
                        quantity: qi,
                        factor,
                        offset,
                        def_text,
                        attrs,
                        scale,
                    });
                }
            }
        }

        // Each quantity becomes a trait in the same module as the unit types.
        for q in &model.quantities {
            if unit_names.contains_key(&q.name.to_string()) {
                return Err(error(
                    q.name.span(),
                    format!(
                        "quantity `{}` has the same name as a unit; each quantity gets a trait of its name next to the unit types",
                        q.name
                    ),
                ));
            }
        }

        model.build_dim_rules(&input.relations, &quantity_index)?;
        model.build_scale_rows(&marker_index);
        Ok(model)
    }

    fn build_dim_rules(
        &mut self,
        relations: &[crate::parse::RelationDecl],
        quantity_index: &HashMap<String, usize>,
    ) -> syn::Result<()> {
        // (op, lhs, rhs) -> (out, text of the relation that defined it)
        let mut rules: BTreeMap<(Op, usize, usize), (Option<usize>, String)> = BTreeMap::new();
        let mut add = |op: Op,
                       lhs: usize,
                       rhs: usize,
                       out: Option<usize>,
                       span: Span,
                       text: &str| {
            match rules.get(&(op, lhs, rhs)) {
                Some((existing, _)) if *existing == out => Ok(()),
                Some((_, prev)) => Err(error(
                    span,
                    format!(
                        "`{text}` conflicts with `{prev}`: both decide the result of the same operation"
                    ),
                )),
                None => {
                    rules.insert((op, lhs, rhs), (out, text.to_owned()));
                    Ok(())
                }
            }
        };

        for r in relations {
            let find = |id: &Ident| {
                quantity_index
                    .get(&id.to_string())
                    .copied()
                    .ok_or_else(|| error(id.span(), format!("unknown quantity `{id}`")))
            };
            let (out, lhs, rhs) = (find(&r.out)?, find(&r.lhs)?, find(&r.rhs)?);
            let text = format!("{} = {} {} {}", r.out, r.lhs, op_symbol(r.op), r.rhs);
            let span = r.out.span();
            match r.op {
                // out = lhs * rhs
                Op::Mul => {
                    add(Op::Mul, lhs, rhs, Some(out), span, &text)?;
                    add(Op::Mul, rhs, lhs, Some(out), span, &text)?;
                    add(Op::Div, out, lhs, Some(rhs), span, &text)?;
                    add(Op::Div, out, rhs, Some(lhs), span, &text)?;
                }
                // out = lhs / rhs
                Op::Div => {
                    add(Op::Div, lhs, rhs, Some(out), span, &text)?;
                    add(Op::Mul, out, rhs, Some(lhs), span, &text)?;
                    add(Op::Mul, rhs, out, Some(lhs), span, &text)?;
                    add(Op::Div, lhs, out, Some(rhs), span, &text)?;
                }
            }
            for q in [out, lhs, rhs] {
                if !self.quantities[q].relations.contains(&text) {
                    self.quantities[q].relations.push(text.clone());
                }
            }
        }

        // Same-quantity ratios are plain numbers: Volts / Volts = f32.
        for (qi, q) in self.quantities.iter().enumerate() {
            let text = format!("{0} / {0} = f32", q.name);
            add(Op::Div, qi, qi, None, q.name.span(), &text)?;
        }

        self.dim_rules = rules
            .into_iter()
            .map(|((op, lhs, rhs), (out, _))| DimRule { op, lhs, rhs, out })
            .collect();
        Ok(())
    }

    /// Decides the scale of `a op b` for every pair of scales in use.
    ///
    /// - Two powers of ten: exponents add/subtract. Always emitted, even when
    ///   no unit has the result, so the error names the missing scale.
    /// - Affine scales (with an offset) only combine with `Exp<0>`, i.e.
    ///   scaling by a plain `f32`: `x * 2.0`, `2.0 * x` and `x / 2.0`.
    /// - Otherwise the exact product/quotient is looked up: a power of ten,
    ///   or a marker some unit already uses. If neither, no row: the result
    ///   is an `UnknownUnit` with a `Product`/`Quotient` scale.
    fn build_scale_rows(&mut self, marker_index: &HashMap<(Rational, Rational), usize>) {
        let mut exps: BTreeSet<i8> = BTreeSet::from([0]);
        for unit in &self.units {
            if let ScaleRef::Exp(e) = unit.scale {
                exps.insert(e);
            }
        }
        let scales: Vec<ScaleRef> = exps
            .into_iter()
            .map(ScaleRef::Exp)
            .chain((0..self.markers.len()).map(ScaleRef::Marker))
            .collect();

        for &lhs in &scales {
            for &rhs in &scales {
                for op in [Op::Mul, Op::Div] {
                    let (fl, ol) = self.scale_value(lhs);
                    let (fr, or) = self.scale_value(rhs);
                    let out = match (lhs, rhs) {
                        (ScaleRef::Exp(a), ScaleRef::Exp(b)) => {
                            Some(ScaleRef::Exp(if op == Op::Mul { a + b } else { a - b }))
                        }
                        _ if !ol.is_zero() || !or.is_zero() => {
                            if !ol.is_zero() && rhs == ScaleRef::Exp(0) {
                                Some(lhs)
                            } else if op == Op::Mul && !or.is_zero() && lhs == ScaleRef::Exp(0) {
                                Some(rhs)
                            } else {
                                None
                            }
                        }
                        _ => {
                            let p = if op == Op::Mul {
                                fl.mul(fr)
                            } else {
                                fl.div(fr)
                            };
                            p.and_then(|p| match p.pow10_exponent() {
                                Some(e) if e.abs() <= 2 * MAX_EXP => {
                                    i8::try_from(e).ok().map(ScaleRef::Exp)
                                }
                                Some(_) => None,
                                None => marker_index
                                    .get(&(p, Rational::ZERO))
                                    .map(|&i| ScaleRef::Marker(i)),
                            })
                        }
                    };
                    if let Some(out) = out {
                        self.scale_rows.push(ScaleRow { op, lhs, rhs, out });
                    }
                }
            }
        }
        self.operand_scales = scales;
    }
}
