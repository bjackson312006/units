//! Module for syntax of `quantities.units`.

use syn::{
    Attribute, BinOp, Expr, Ident, LitStr, Token, braced, bracketed,
    parse::{Parse, ParseStream},
    punctuated::Punctuated,
};

mod kw {
    syn::custom_keyword!(quantity);
    syn::custom_keyword!(relation);
    syn::custom_keyword!(prefixes);
    syn::custom_keyword!(all);
}

/// Models an SI prefix.
pub struct Prefix {
    /// Name used in `prefixes: [...]`.
    pub word: &'static str,
    /// Text prepended to the unit name.
    pub name: &'static str,
    /// Text prepended to the unit symbol.
    pub symbol: &'static str,
    /// Prefix's power of ten.
    pub exp: i8,
}

const fn prefix(word: &'static str, name: &'static str, symbol: &'static str, exp: i8) -> Prefix {
    Prefix {
        word,
        name,
        symbol,
        exp,
    }
}

pub const PREFIXES: [Prefix; 16] = [
    prefix("exa", "Exa", "E", 18),
    prefix("peta", "Peta", "P", 15),
    prefix("tera", "Tera", "T", 12),
    prefix("giga", "Giga", "G", 9),
    prefix("mega", "Mega", "M", 6),
    prefix("kilo", "Kilo", "k", 3),
    prefix("hecto", "Hecto", "h", 2),
    prefix("deca", "Deca", "da", 1),
    prefix("deci", "Deci", "d", -1),
    prefix("centi", "Centi", "c", -2),
    prefix("milli", "Milli", "m", -3),
    prefix("micro", "Micro", "µ", -6),
    prefix("nano", "Nano", "n", -9),
    prefix("pico", "Pico", "p", -12),
    prefix("femto", "Femto", "f", -15),
    prefix("atto", "Atto", "a", -18),
];

pub struct Input {
    pub quantities: Vec<QuantityDecl>,
    pub relations: Vec<RelationDecl>,
}

pub struct QuantityDecl {
    pub attrs: Vec<Attribute>,
    pub name: Ident,
    pub units: Vec<UnitDecl>,
}

pub struct UnitDecl {
    pub attrs: Vec<Attribute>,
    pub name: Ident,
    pub symbol: LitStr,
    pub def: UnitDef,
    /// List of all requested prefixes for a unit declaration (both in the prefix struct and raw token)
    pub prefixes: Vec<(Ident, &'static Prefix)>,
    /// `prefixes` but for the right-hand unit (the second list in `prefixes: ... / ...` or `prefixes: ... * ...`). This is only relevant for `UnitDef::Compound`.
    pub rhs_prefixes: Vec<(Ident, &'static Prefix)>,
}

/// Models the `= ...` part of a unit declaration.
pub enum UnitDef {
    /// No definition, meaning this is the SI unit.
    Base,
    /// Formula in terms of `x` (e.g., `x * 0.3048`).
    Formula(Expr),
    /// A product or quotient of two other units (e.g., `Ohms * Meters` or `Ohms / Meters`).
    Compound { op: Op, lhs: Ident, rhs: Ident },
}

impl UnitDef {
    fn from_expression(expr: Expr) -> UnitDef {
        if let Expr::Binary(binary) = &expr
            && let (Some(lhs), Some(rhs)) = (unit_name(&binary.left), unit_name(&binary.right))
        {
            match binary.op {
                BinOp::Mul(_) => return UnitDef::Compound { op: Op::Mul, lhs, rhs },
                BinOp::Div(_) => return UnitDef::Compound { op: Op::Div, lhs, rhs },
                _ => {}
            }
        }
        UnitDef::Formula(expr)
    }
}

/// Checks if `expr` is just the name of a unit. If so, returns the name. Otherwise, returns `None`.
fn unit_name(expr: &Expr) -> Option<Ident> {
    let Expr::Path(path) = expr else { return None };
    path.path.get_ident().filter(|id| *id != "x").cloned()
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Op {
    Mul,
    Div,
}

impl Parse for Op {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let lookahead = input.lookahead1();
        if lookahead.peek(Token![*]) {
            input.parse::<Token![*]>()?;
            Ok(Op::Mul)
        } else if lookahead.peek(Token![/]) {
            input.parse::<Token![/]>()?;
            Ok(Op::Div)
        } else {
            Err(lookahead.error())
        }
    }
}

pub struct RelationDecl {
    pub out: Ident,
    pub lhs: Ident,
    pub op: Op,
    pub rhs: Ident,
}

impl Parse for Input {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let mut quantities = Vec::new();
        let mut relations = Vec::new();
        while !input.is_empty() {
            let attrs = input.call(Attribute::parse_outer)?;
            let lookahead = input.lookahead1();
            if lookahead.peek(kw::quantity) {
                input.parse::<kw::quantity>()?;
                let name = input.parse()?;
                let body;
                braced!(body in input);
                let mut units = Vec::new();
                while !body.is_empty() {
                    units.push(body.parse()?);
                }
                quantities.push(QuantityDecl { attrs, name, units });
            } else if lookahead.peek(kw::relation) {
                input.parse::<kw::relation>()?;
                if let Some(attr) = attrs.first() {
                    return Err(syn::Error::new_spanned(
                        attr,
                        "relations don't take attributes",
                    ));
                }
                let out = input.parse()?;
                input.parse::<Token![=]>()?;
                let lhs = input.parse()?;
                let op = input.parse()?;
                let rhs = input.parse()?;
                input.parse::<Token![;]>()?;
                relations.push(RelationDecl { out, lhs, op, rhs });
            } else {
                return Err(lookahead.error());
            }
        }
        Ok(Input { quantities, relations })
    }
}

impl Parse for UnitDecl {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let attrs = input.call(Attribute::parse_outer)?;
        let name = input.parse()?;
        let symbol = input.parse()?;
        let def = if input.peek(Token![=]) {
            input.parse::<Token![=]>()?;
            UnitDef::from_expression(input.parse()?)
        } else {
            UnitDef::Base
        };
        let (mut prefixes, mut rhs_prefixes) = (Vec::new(), Vec::new());
        if input.peek(Token![,]) {
            input.parse::<Token![,]>()?;
            input.parse::<kw::prefixes>()?;
            input.parse::<Token![:]>()?;
            prefixes = parse_prefixes(input)?;
            if input.peek(Token![*]) || input.peek(Token![/]) {
                let span = input.span();
                let prefix_op = input.parse::<Op>()?;
                if !matches!(def, UnitDef::Compound { op, .. } if op == prefix_op) {
                    return Err(syn::Error::new(
                        span,
                        "you cannot add a second list of prefixes unless the unit is defined with the same operator (e.g., `= Ohms / Meters, prefixes: [kilo] / [milli]`)",
                    ));
                }
                rhs_prefixes = parse_prefixes(input)?;
            }
        }
        input.parse::<Token![;]>()?;
        Ok(UnitDecl { attrs, name, symbol, def, prefixes, rhs_prefixes })
    }
}

/// Parses either `all` or a list of prefixes (e.g., `[kilo, milli]`).
fn parse_prefixes(input: ParseStream) -> syn::Result<Vec<(Ident, &'static Prefix)>> {
    if input.peek(kw::all) {
        let all = input.parse::<kw::all>()?;
        return Ok(PREFIXES.iter().map(|p| (Ident::new(p.word, all.span), p)).collect());
    }
    let list;
    bracketed!(list in input);
    Punctuated::<Ident, Token![,]>::parse_terminated(&list)?.into_iter().map(|word| {
        let Some(p) = PREFIXES.iter().find(|p| word == p.word) else {
            let known: Vec<_> = PREFIXES.iter().map(|p| p.word).collect();
            return Err(syn::Error::new(
                word.span(),
                format!(
                    "unknown SI prefix `{word}`. Expected one of: {}",
                    known.join(", ")
                ),
            ));
        };
        Ok((word, p))
    }).collect()
}
