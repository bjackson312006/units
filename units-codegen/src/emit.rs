//! Code generation.

use std::cmp::Ordering;
use std::collections::{BTreeSet, HashMap};

use proc_macro2::{Ident, TokenStream};
use quote::{format_ident, quote};

use crate::exponents::exponent_tokens;
use crate::model::{Model, ScaleRef, Unit};
use crate::parse::Op;
use crate::rational::Rational;

/// Returns a vec of `(filename, contents)` elements, where each element is a generated file. The first element is the root module.
pub fn emit(m: &Model) -> Vec<(String, TokenStream)> {
    let by_scale: Vec<Vec<usize>> = (0..m.quantities.len()).map(|qi| units_by_scale(m, qi)).collect();
    let dims = (0..m.quantities.len()).map(|qi| dim_tokens(m, qi));
    let named_scales = (0..m.named_scales.len()).map(|i| named_scale_tokens(m, i));
    let modules: Vec<Ident> = m.quantities.iter().map(|q| format_ident!("{}", snake(&q.name))).collect();
    let dim_table = dim_table_tokens(m);
    let scale_table = scale_table_tokens(m);
    let named_fallbacks = named_fallback_tokens(m);
    let exponents = exponent_tokens(m, &result_scales(m), |q| dim_path(m, q), |s| scale_path(m, s));

    let root = quote! {
        #(mod #modules;)*
        #(pub use #modules::*;)*

        mod f32_ext;
        pub use f32_ext::F32Ext;

        /// Module containing dimension marker types. 
        /// 
        /// You do not need to use these directly. They are just for error messages and the type solver. 
        /// They include some nice docs showing all the individual units for each dimension though, in case you want to see that.
        pub mod dim {
            pub use crate::internal::{Dimension, Scalar};
            #(#dims)*
        }

        /// Module containig all the different scales used in this crate.
        /// 
        /// Most scales are just the standard SI scales (`Exp` and `ExpNeg`). However, there's also some special scales for weird imperial units.
        pub mod scale {
            pub use crate::internal::{Exp, ExpNeg, Scale};
            #(#named_scales)*
        }

        #dim_table
        #scale_table
        #named_fallbacks
        #exponents
    };

    let quantities = modules.iter().enumerate().map(|(qi, module)| {
        let quantity_trait = quantity_trait_tokens(m, qi, &by_scale[qi]);
        let units = m.units.iter().filter(|u| u.quantity == qi).map(|u| unit_tokens(m, u, &by_scale[qi]));
        (module.to_string(), quote! {
            use super::*;
            #quantity_trait
            #(#units)*
        })
    });
    let f32_ext = ("f32_ext".to_owned(), f32_ext_tokens(m, &by_scale));
    std::iter::once(("mod".to_owned(), root)).chain(quantities).chain([f32_ext]).collect()
}

/// Generates the `F32Ext` trait, which has one method per unit (e.g., `12.0_f32.volts()`). `by_scale` must have the units of every quantity.
fn f32_ext_tokens(m: &Model, by_scale: &[Vec<usize>]) -> TokenStream {
    let units = || by_scale.iter().flatten().map(|&ui| &m.units[ui].name);
    let methods = units().map(|ty| {
        let method = format_ident!("{}", snake(ty));
        let doc = format!("Types this `f32` as [`{ty}`](crate::{ty}).");
        quote! {
            #[doc = #doc]
            #[must_use]
            fn #method(self) -> #ty;
        }
    });
    let impls = units().map(|ty| {
        let method = format_ident!("{}", snake(ty));
        quote!(#[inline] fn #method(self) -> #ty { #ty::new(self) })
    });
    quote! {
        use super::*;

        /// Extension trait that allows you to type any `f32` as a unit.
        ///
        /// All of these methods are zero-cost. They do not perform any conversions. They just forward to the `new` method on the unit type.
        ///
        /// # Example
        /// ```rust
        /// use units::*;
        ///
        /// let temp: Celsius = 0.34_f32.celsius();
        /// assert_eq!(temp, Celsius::new(0.34));
        /// ```
        ///
        /// # Note
        /// Trait methods can't be called in `const`. If you are in a const context, you should use the `new` method on the unit type (e.g., `Celsius::new(0.34)`).
        pub trait F32Ext {
            #(#methods)*
        }

        impl F32Ext for f32 {
            #(#impls)*
        }
    }
}

/// Returns an iterator over all the quantities.
fn operand_dims(m: &Model) -> impl Iterator<Item = Option<usize>> + Clone {
    std::iter::once(None).chain((0..m.quantities.len()).map(Some))
}

fn dim_path(m: &Model, q: Option<usize>) -> TokenStream {
    match q {
        Some(q) => {
            let name = &m.quantities[q].name;
            quote!(dim::#name)
        }
        None => quote!(dim::Scalar),
    }
}

/// Generate `MulScaleOf`/`DivScaleOf` for `l op r`. `rows` must be every row in `Model::scale_rows`.
///
/// If any units are defined as a product/quotient of these two quantities, this looks at the exact units being combined. If that wouldn't
/// change anything (because all of the units already have the scale you'd normally get), this just forwards to `MulScale`/`DivScale`.
fn scale_of_tokens(m: &Model, rows: &HashMap<(Op, ScaleRef, ScaleRef), ScaleRef>, op: Op, l: Option<usize>, r: usize) -> TokenStream {
    let (lp, rp) = (dim_path(m, l), dim_path(m, Some(r)));
    let (scale_of, by_scale) = match op {
        Op::Mul => (quote!(crate::internal::MulScaleOf), quote!(crate::internal::MulScale)),
        Op::Div => (quote!(crate::internal::DivScaleOf), quote!(crate::internal::DivScale)),
    };
    let exact: HashMap<(usize, usize), ScaleRef> = m.units.iter()
        .filter_map(|u| Some((u.compound.filter(|c| c.op == op)?, u.scale)))
        .flat_map(|(compound, scale)| compound.operands().map(move |operands| (operands, scale)))
        .filter(|&((a, b), scale)| {
            let (a, b) = (&m.units[a], &m.units[b]);
            Some(a.quantity) == l && b.quantity == r && rows.get(&(op, a.scale, b.scale)) != Some(&scale)
        })
        .collect();
    let Some(l) = l.filter(|_| !exact.is_empty()) else {
        return quote! {
            impl<A: #by_scale<B>, B: crate::internal::Scale> #scale_of<#rp, A, B> for #lp { type Output = A::Output; }
        };
    };
    let mut out = TokenStream::new();
    for &lhs in &m.quantities[l].units {
        for &rhs in &m.quantities[r].units {
            let (a, b) = (scale_path(m, m.units[lhs].scale), scale_path(m, m.units[rhs].scale));
            let scale = exact.get(&(lhs, rhs)).map_or_else(
                || quote!(<#a as #by_scale<#b>>::Output),
                |&s| scale_path(m, s),
            );
            out.extend(quote! {
                impl #scale_of<#rp, #a, #b> for #lp { type Output = #scale; }
            });
        }
    }
    out
}

/// Generate `MulDimension`, `DivDimension`, `MulScaleOf`, `DivScaleOf`, and `CombineDim` for every pair of operand quantities.
fn dim_table_tokens(m: &Model) -> TokenStream {
    let rules: HashMap<(Op, usize, usize), Option<usize>> = m.dim_rules.iter().map(|r| ((r.op, r.lhs, r.rhs), r.out)).collect();
    let rows = scale_rows(m);
    let mut out = TokenStream::new();
    for l in operand_dims(m) {
        for r in operand_dims(m) {
            let (lp, rp) = (dim_path(m, l), dim_path(m, r));
            if let Some(b) = r {
                let (mul, div) = match l {
                    None => (rp.clone(), quote!(crate::unknown::ops::Div<#lp, #rp>)),
                    Some(a) => (
                        rules.get(&(Op::Mul, a, b)).map_or_else(
                            || quote!(crate::unknown::ops::Mul<#lp, #rp>),
                            |&o| dim_path(m, o),
                        ),
                        rules.get(&(Op::Div, a, b)).map_or_else(
                            || quote!(crate::unknown::ops::Div<#lp, #rp>),
                            |&o| dim_path(m, o),
                        ),
                    ),
                };
                out.extend(quote! {
                    impl crate::internal::MulDimension<#rp> for #lp { type Output = #mul; }
                    impl crate::internal::DivDimension<#rp> for #lp { type Output = #div; }
                });
                out.extend(scale_of_tokens(m, &rows, Op::Mul, l, b));
                out.extend(scale_of_tokens(m, &rows, Op::Div, l, b));
            }
            if l != r {
                out.extend(quote! {
                    impl<Op: crate::internal::CombineOp> crate::internal::CombineDim<#rp, Op> for #lp {
                        type Output = <Op as crate::internal::CombineOp>::DimOf<#lp, #rp>;
                    }
                });
            }
        }
    }
    out
}

/// Returns `Model::scale_rows` as a map of `(op, lhs, rhs)` to `out`.
fn scale_rows(m: &Model) -> HashMap<(Op, ScaleRef, ScaleRef), ScaleRef> {
    m.scale_rows.iter().map(|r| ((r.op, r.lhs, r.rhs), r.out)).collect()
}

/// Generate `MulScale`, `DivScale`, and `CombineScale` for every pair of operand scales.
fn scale_table_tokens(m: &Model) -> TokenStream {
    let rows = scale_rows(m);
    let mut out = TokenStream::new();
    for &l in &m.operand_scales {
        for &r in &m.operand_scales {
            let (lp, rp) = (scale_path(m, l), scale_path(m, r));
            let mul = rows.get(&(Op::Mul, l, r)).map_or_else(
                || quote!(crate::unknown::ops::Mul<#lp, #rp>),
                |&o| scale_path(m, o),
            );
            let div = rows.get(&(Op::Div, l, r)).map_or_else(
                || quote!(crate::unknown::ops::Div<#lp, #rp>),
                |&o| scale_path(m, o),
            );
            out.extend(quote! {
                impl crate::internal::MulScale<#rp> for #lp { type Output = #mul; }
                impl crate::internal::DivScale<#rp> for #lp { type Output = #div; }
            });
            if l != r {
                out.extend(quote! {
                    impl<Op: crate::internal::CombineOp> crate::internal::CombineScale<#rp, Op> for #lp {
                        type Output = <Op as crate::internal::CombineOp>::ScaleOf<#lp, #rp>;
                    }
                });
            }
        }
    }
    out
}

/// Returns every scale that a unit or an operation between two units can have.
fn result_scales(m: &Model) -> BTreeSet<ScaleRef> {
    m.operand_scales.iter().copied().chain(m.scale_rows.iter().map(|r| r.out)).collect()
}

fn named_fallback_tokens(m: &Model) -> TokenStream {
    let scales = result_scales(m);
    let declared: HashMap<(usize, ScaleRef), &Ident> =
        m.units.iter().map(|u| ((u.quantity, u.scale), &u.name)).collect();
    let named = |q: Option<usize>, s: ScaleRef| match q {
        Some(q) => declared.get(&(q, s)).map(|name| quote!(crate::#name)),
        None => (s == ScaleRef::Exp(0)).then(|| quote!(f32)),
    };
    let mut out = TokenStream::new();
    for q in operand_dims(m) {
        let d = dim_path(m, q);
        for &s in &scales {
            if named(q, s).is_none() {
                // For scales like `OhmsPerMillimeterScale`, other quantities should just use the normal version of the scale (`Exp<3>`).
                let canonical = m.canonical_scale(s);
                let (sp, cp) = (scale_path(m, s), scale_path(m, canonical));
                let ty = named(q, canonical).unwrap_or_else(|| quote!(crate::unknown::UnknownUnit<#d, #cp>));
                out.extend(quote! {
                    impl crate::internal::Named<#sp> for #d {
                        type T = #ty;
                    }
                });
            }
        }
        for marker in [
            quote!(Mul),
            quote!(Div),
            quote!(Add),
            quote!(Sub),
            quote!(Rem),
        ] {
            out.extend(quote! {
                impl<A: crate::internal::Scale, B: crate::internal::Scale>
                    crate::internal::Named<crate::unknown::ops::#marker<A, B>> for #d
                {
                    type T = crate::unknown::UnknownUnit<#d, crate::unknown::ops::#marker<A, B>>;
                }
            });
        }
    }
    out
}

/// Get a vec of quantity `qi`'s units.
fn units_by_scale(m: &Model, qi: usize) -> Vec<usize> {
    let mut units = m.quantities[qi].units.clone();
    units.sort_by(|&a, &b| {
        match m.units[b].factor.div(m.units[a].factor) {
            Some(r) => r.num.cmp(&r.den),
            None => Ordering::Equal,
        }
    });
    units
}

/// Turns CamelCase into snake_case
fn snake(name: &Ident) -> String {
    words(&name.to_string()).replace(' ', "_")
}

/// Returns `as_...` and `into_...` names for unit `u`.
fn conversion_names(u: &Unit) -> (Ident, Ident) {
    let snake = snake(&u.name);
    (
        format_ident!("as_{snake}"),
        format_ident!("into_{snake}"),
    )
}

/// Returns rustdoc for conversion to unit `u`.
fn conversion_doc(_m: &Model, u: &Unit) -> String {
    format!("Converts to [`{0}`](crate::{0}) (`{1}`).", u.name, u.symbol)

    // old more fancy doc generaiton that i think i don't want to use because it overloads u with information
    // if u.scale == ScaleRef::Exp(0) {
    //     format!("Converts to [`{0}`](crate::{0}) (`{1}`).", u.name, u.symbol)
    // } else {
    //     format!("Converts to [`{0}`](crate::{0}) (`{1}`). {2}.", u.name, u.symbol, definition(m, u))
    // }
}

/// Generates the body and rustdocs for the conversion method between `from` to `to`.
fn conversion_body(m: &Model, from: &Unit, to: &Unit) -> (TokenStream, String) {
    let ty = &to.name;
    match conversion_expr(from, to, quote!(self.0)) {
        Ok((expr, text)) => (
            quote!(#ty(#expr)),
            format!(
                "{}\n\nComputes `{text}`.",
                conversion_doc(m, to)
            ),
        ),
        Err(msg) => (quote!(::core::compile_error!(#msg)), msg),
    }
}

/// Generates the arithmetic to convert `x` (a value stored in `from`) to `to`.
fn conversion_expr(from: &Unit, to: &Unit, x: TokenStream) -> Result<(TokenStream, String), String> {
    let fail = |what: &str| {
        format!(
            "converting `{}` to `{}`: the {what} doesn't fit in the exact arithmetic or in an `f32`",
            from.name, to.name
        )
    };
    let k = from.factor.div(to.factor).ok_or_else(|| fail("factor"))?;
    let offset = from.offset.sub(to.offset).and_then(|o| o.div(to.factor)).ok_or_else(|| fail("offset"))?;
    let shift = if offset.is_zero() || k == Rational::ONE {
        None
    } else {
        offset.neg().and_then(|minus_b| minus_b.div(k)).filter(|x0| x0.exact_f32().is_some())
    };

    // Returns `+ c` or `- c` for a nonzero constant, both as tokens and text
    let signed = |value: Rational| -> Result<(TokenStream, String), String> {
        let magnitude = Rational { num: value.num.abs(), den: value.den };
        let (lit, lit_text) = f32_literal(magnitude).ok_or_else(|| fail("offset"))?;
        Ok(if value.num < 0 {
            (quote!(- #lit), format!("- {lit_text}"))
        } else {
            (quote!(+ #lit), format!("+ {lit_text}"))
        })
    };

    let (mut tokens, mut text) = (x, String::from("self"));
    if let Some(x0) = shift {
        let (term, term_text) = signed(x0.neg().ok_or_else(|| fail("offset"))?)?;
        tokens = quote!((#tokens #term));
        text = format!("({text} {term_text})");
    }
    if k != Rational::ONE {
        let (op, sym, value) = if k.num == 1 {
            (quote!(/), "/", Rational { num: k.den, den: 1 })
        } else {
            (quote!(*), "*", k)
        };
        let (lit, lit_text) = f32_literal(value).ok_or_else(|| fail("factor"))?;
        tokens = quote!(#tokens #op #lit);
        text = format!("{text} {sym} {lit_text}");
    }
    if shift.is_none() && !offset.is_zero() {
        let (term, term_text) = signed(offset)?;
        tokens = quote!(#tokens #term);
        text = format!("{text} {term_text}");
    }
    Ok((tokens, text))
}

/// Turns a `Rational` into a correctly-rounded `f32`. Returns it in both tokens and text. If this returns `None`, it means that the `Rational` overflows/underflows an `f32`.
fn f32_literal(r: Rational) -> Option<(TokenStream, String)> {
    let value = r.to_f32();
    if !value.is_finite() || value == 0.0 {
        return None;
    }
    let text = format!("{value:?}");
    let lit = syn::LitFloat::new(&text, proc_macro2::Span::call_site());
    Some((quote!(#lit), text))
}

/// Returns quantity trait implementation for quantity `qi`.
fn quantity_trait_tokens(m: &Model, qi: usize, units: &[usize]) -> TokenStream {
    let q = &m.quantities[qi];
    let name = &q.name;
    let attrs = &q.attrs;
    let quantity_words = words(&name.to_string());
    let doc = format!(
        "\n\nThis trait is implemented by every {quantity_words} unit.\n\n\
         This trait provides one `as_*` (copying) and one `into_*` (consuming) method per {quantity_words} \
         unit. This trait also provides `Into` impls every {quantity_words} unit.\n\n# Note\n All these trait methods do
         is forward to the const-compatible inherent methods on the types. If you are in a const context, you should use the
         const-compatible inherent methods."
    );
    let unit_names = units.iter().map(|&ui| &m.units[ui].name);
    let as_fns = units.iter().map(|&ui| {
        let target = &m.units[ui];
        let (as_name, _) = conversion_names(target);
        let (ty, doc) = (&target.name, conversion_doc(m, target));
        quote! {
            #[doc = #doc]
            fn #as_name(&self) -> #ty;
        }
    });
    let into_fns = units.iter().map(|&ui| {
        let target = &m.units[ui];
        let (_, into_name) = conversion_names(target);
        let (ty, doc) = (&target.name, conversion_doc(m, target));
        quote! {
            #[doc = #doc]
            fn #into_name(self) -> #ty;
        }
    });
    quote! {
        #(#attrs)*
        #[doc = #doc]
        pub trait #name: ::core::marker::Copy + #(::core::convert::Into<#unit_names>)+* {
            #(#as_fns)*
            #(#into_fns)*
        }
    }
}

fn scale_path(m: &Model, s: ScaleRef) -> TokenStream {
    match s {
        ScaleRef::Exp(e) => {
            // Delegate to either ExpNeg or Exp depending on sign of exponent.
            let abs = proc_macro2::Literal::u8_unsuffixed(e.unsigned_abs());
            if e < 0 {
                quote!(crate::internal::ExpNeg<#abs>)
            } else {
                quote!(crate::internal::Exp<#abs>)
            }
        }
        ScaleRef::NamedScale(i) => {
            let name = &m.named_scales[i].name;
            quote!(scale::#name)
        }
    }
}

/// Convert CamelCase to normal words (e.g., "MilliampHours" to "milliamp hours")
fn words(name: &str) -> String {
    let mut out = String::new();
    for (i, c) in name.chars().enumerate() {
        if c.is_uppercase() && i > 0 {
            out.push(' ');
        }
        out.extend(c.to_lowercase());
    }
    out
}

fn unit_link(u: &Unit) -> String { format!("[`{0}`](crate::{0})", u.name) }

/// Returns a rustdoc saying what a unit is relative to the quantity's SI unit
fn definition(m: &Model, u: &Unit) -> String {
    let quantity = &m.quantities[u.quantity];
    let base = quantity.base.map(|b| &m.units[b]);
    match (base, &u.def_text) {
        (Some(b), _) if std::ptr::eq(b, u) => "coherent SI unit".to_owned(),
        (Some(b), Some(def)) => format!("{} = {def}, x in {}", b.symbol, u.symbol),
        (Some(b), None) if !u.offset.is_zero() => format!(
            "{} = x ⋅ {} + {}, x in {}",
            b.symbol,
            u.factor.describe(),
            u.offset.describe(),
            u.symbol
        ),
        (Some(b), None) => format!("1 {} = {} {}", u.symbol, u.factor.describe(), b.symbol),
        (None, _) => {
            let offset = if u.offset.is_zero() {
                String::new()
            } else {
                format!(" + {}", u.offset.describe())
            };
            format!("SI value = x ⋅ {}{offset}", u.factor.describe())
        }
    }
}

fn dim_tokens(m: &Model, qi: usize) -> TokenStream {
    let q = &m.quantities[qi];
    let name = &q.name;
    let attrs = &q.attrs;
    let mut doc = format!(
        "\n\nDimension marker type for {}. This is used by the type system and for error messages. You should not need to use this directly.\n\n\
         # Units\n\n| Type | Symbol | Definition |\n|---|---|---|\n",
        words(&name.to_string())
    );
    for &ui in &q.units {
        let u = &m.units[ui];
        doc += &format!(
            "| {} | `{}` | {} |\n",
            unit_link(u),
            u.symbol,
            definition(m, u)
        );
    }
    doc += "\n# Relations\n\n";
    for r in &q.relations {
        doc += &format!("- `{r}`\n");
    }
    let has_offset = q.units.iter().any(|&ui| !m.units[ui].offset.is_zero());
    let except = if has_offset {
        ". Units with an offset (e.g., °C) do not use this."
    } else {
        ""
    };
    doc += &format!("- `{name} / {name} = f32` (a ratio of two values in the same unit{except})\n");
    quote! {
        #(#attrs)*
        #[doc = #doc]
        pub struct #name;
        impl crate::internal::sealed::Sealed for #name {}
    }
}

fn named_scale_tokens(m: &Model, i: usize) -> TokenStream {
    let named_scale = &m.named_scales[i];
    let name = &named_scale.name;
    let users: Vec<String> = named_scale.units.iter().map(|&u| unit_link(&m.units[u])).collect();
    let offset = if named_scale.offset.is_zero() {
        String::new()
    } else {
        format!(" + {}", named_scale.offset.describe())
    };
    let mut doc = format!(
        "Scale of {}: SI base = self * {}{offset}.",
        users.join(", "),
        named_scale.factor.describe()
    );
    if let Some(original) = named_scale.same_as {
        let twin = m.units.iter().find(|u| u.scale == original && named_scale.units.iter().any(|&i| m.units[i].quantity == u.quantity));
        if let Some(twin) = twin {
            doc += &format!("\n\nThis is the same scale as {}. It is a separate type so that the units are different types.", unit_link(twin));
        }
    }
    quote! {
        #[doc = #doc]
        pub struct #name;
        impl crate::internal::sealed::Sealed for #name {}
    }
}

/// Returns the implementation for a unit type `u` (including its methods and impls). `siblings` must be every unit type of the same quantity (including `u`). Order `siblings` by largest-first.
fn unit_tokens(m: &Model, u: &Unit, siblings: &[usize]) -> TokenStream {
    let name = &u.name;
    let quantity = &m.quantities[u.quantity];
    let dim = &quantity.name;
    let scale = scale_path(m, u.scale);
    let symbol = &u.symbol;
    let suffix = format!(" {symbol}");
    let attrs = &u.attrs;
    let plural = words(&name.to_string());
    let _proc_macroquantity_words = words(&dim.to_string());

    let doc = format!(
        "Represents an `f32` in units of {plural}.\n\n\
         This type is just an `f32`, but with stronger typing and built-in conversion methods. You can unwrap/type-erase it
         with the zero-cost [Self::into_f32] and [Self::as_f32] methods.\n\n# Notes\n* You can
         use this type in arithmetic with other unit types. The type system will output the correct resulting
         type of an operation. However, if an operation doesn't have a resulting strong-type, the result
         will be an [`UnknownUnit`](crate::UnknownUnit).\n\n* No conversions will ever be performed implicitly/under-the-hood for this
         type. You must explicitly call a conversion method if you want to make a conversion. Again, this type
         should just be thought of as an `f32`.",
    );
    let zero_doc = format!("Zero {plural}.");
    let new_doc = format!("Types `value` as {plural}. This is a zero-cost operation.\n\n# Parameters\n* `value` - Raw `f32`. Should be in {plural}.");
    let raw_doc = format!("Gets the raw `f32` value (in {plural}).\n\nThis does not perform any conversions. It is a zero-cost operation.");

    let others: Vec<&Unit> = siblings.iter().map(|&i| &m.units[i]).filter(|o| !std::ptr::eq(*o, u)).collect();
    let as_methods = others.iter().map(|target| {
        let (as_name, _) = conversion_names(target);
        let ty = &target.name;
        let (body, doc) = conversion_body(m, u, target);
        quote! {
            #[doc = #doc]
            #[inline]
            #[must_use]
            pub const fn #as_name(&self) -> #ty {
                #body
            }
        }
    });
    let into_methods = others.iter().map(|target| {
        let (_, into_name) = conversion_names(target);
        let ty = &target.name;
        let (body, doc) = conversion_body(m, u, target);
        quote! {
            #[doc = #doc]
            #[inline]
            #[must_use]
            pub const fn #into_name(self) -> #ty {
                #body
            }
        }
    });
    let from_impls = others.iter().map(|target| {
        let (_, into_name) = conversion_names(target);
        let ty = &target.name;
        quote! {
            impl ::core::convert::From<#name> for #ty {
                #[inline]
                fn from(value: #name) -> #ty {
                    value.#into_name()
                }
            }
        }
    });

    let trait_as = siblings.iter().map(|&i| {
        let target = &m.units[i];
        let (as_name, _) = conversion_names(target);
        let ty = &target.name;
        if std::ptr::eq(target, u) {
            quote!(#[inline] fn #as_name(&self) -> #ty { *self })
        } else {
            quote!(#[inline] fn #as_name(&self) -> #ty { #name::#as_name(self) })
        }
    });
    let trait_into = siblings.iter().map(|&i| {
        let target = &m.units[i];
        let (_, into_name) = conversion_names(target);
        let ty = &target.name;
        if std::ptr::eq(target, u) {
            quote!(#[inline] fn #into_name(self) -> #ty { self })
        } else {
            quote!(#[inline] fn #into_name(self) -> #ty { #name::#into_name(self) })
        }
    });

    quote! {
        #[doc = #doc]
        #(#attrs)*
        #[repr(transparent)]
        #[derive(Clone, Copy, PartialEq, PartialOrd, Default, Debug)]
        pub struct #name(f32);

        // SAFETY: All types here are `#[repr(transparent)]` over `f32`.
        unsafe impl crate::internal::Raw for #name {}

        impl crate::internal::UnitInternal for #name {
            type Dim = dim::#dim;
            type Scale = #scale;
            const SYMBOL: &'static str = #symbol;
        }

        impl crate::internal::Named<#scale> for dim::#dim {
            type T = #name;
        }

        /// Basic methods.
        impl #name {

            #[doc = #new_doc]
            #[inline]
            #[must_use]
            pub const fn new(value: f32) -> Self {
                Self(value)
            }

            #[doc = #raw_doc]
            #[inline]
            #[must_use]
            pub const fn as_f32(&self) -> f32 {
                self.0
            }

            #[doc = #raw_doc]
            #[inline]
            #[must_use]
            pub const fn into_f32(self) -> f32 {
                self.0
            }
        }

        /// Non-consuming scalers.
        impl #name {
            #(#as_methods)*
        }

        /// Consuming scalers.
        impl #name {
            #(#into_methods)*
        }

        /// Arithmetic.
        impl #name {
            /// `self + rhs` but usable in `const`. `rhs` can be any unit or a plain `f32`.
            #[inline]
            #[must_use]
            pub const fn add<R: crate::internal::Operand>(self, rhs: R) -> <Self as crate::internal::CombineBy<R, crate::internal::OpAdd>>::Output
            where
                Self: crate::internal::CombineBy<R, crate::internal::OpAdd>,
            {
                crate::internal::add(self, rhs)
            }

            /// `self - rhs` but usable in `const`. `rhs` can be any unit or a plain `f32`.
            #[inline]
            #[must_use]
            pub const fn sub<R: crate::internal::Operand>(self, rhs: R) -> <Self as crate::internal::CombineBy<R, crate::internal::OpSub>>::Output
            where
                Self: crate::internal::CombineBy<R, crate::internal::OpSub>,
            {
                crate::internal::sub(self, rhs)
            }

            /// `self % rhs` but usable in `const`. `rhs` can be any unit or a plain `f32`.
            #[inline]
            #[must_use]
            pub const fn rem<R: crate::internal::Operand>(self, rhs: R) -> <Self as crate::internal::CombineBy<R, crate::internal::OpRem>>::Output
            where
                Self: crate::internal::CombineBy<R, crate::internal::OpRem>,
            {
                crate::internal::rem(self, rhs)
            }

            /// `-self` but usable in `const`.
            #[inline]
            #[must_use]
            pub const fn neg(self) -> Self {
                Self(-self.0)
            }

            /// `self * rhs` but usable in `const`.
            /// 
            /// ### Parameters
            /// * `rhs` - Value to multiply. Can be another unit or a plain `f32`.
            #[inline]
            #[must_use]
            pub const fn mul<R: crate::internal::Operand>(self, rhs: R) -> <Self as crate::internal::MulBy<R>>::Output
            where
                Self: crate::internal::MulBy<R>,
            {
                crate::internal::mul(self, rhs)
            }

            /// `self / rhs` but usable in `const`.
            /// 
            /// # Parameters
            /// * `rhs` - Value to divide. Can be another unit or a plain `f32`.
            #[inline]
            #[must_use]
            pub const fn div<R: crate::internal::Operand>(self, rhs: R) -> <Self as crate::internal::DivBy<R>>::Output
            where
                Self: crate::internal::DivBy<R>,
            {
                crate::internal::div(self, rhs)
            }

            /// Absolute value.
            #[inline]
            #[must_use]
            pub const fn abs(self) -> Self {
                Self(self.0.abs())
            }

            /// Returns the minimum of the two numbers, ignoring NaN.
            #[inline]
            #[must_use]
            pub const fn min(self, other: Self) -> Self {
                Self(self.0.min(other.0))
            }

            /// Returns the maximum of the two numbers, ignoring NaN.
            #[inline]
            #[must_use]
            pub const fn max(self, other: Self) -> Self {
                Self(self.0.max(other.0))
            }

            /// Restrict a value to a certain interval unless it is NaN.
            /// 
            /// # Panics
            /// Panics if `min > max`, `min` is NaN, or `max` is NaN.
            #[inline]
            #[must_use]
            pub const fn clamp(self, min: Self, max: Self) -> Self {
                Self(self.0.clamp(min.0, max.0))
            }
        }

        /// Unit consts.
        impl #name {
            #[doc = #zero_doc]
            pub const ZERO: Self = Self(0.0_f32);

            /// The unit symbol.
            pub const SYMBOL: &'static str = #symbol;
        }

        impl #dim for #name {
            #(#trait_as)*
            #(#trait_into)*
        }

        impl ::core::convert::From<#name> for f32 {
            #[inline]
            fn from(value: #name) -> f32 {
                value.into_f32()
            }
        }

        #(#from_impls)*

        impl<R: crate::internal::Operand> ::core::ops::Add<R> for #name
        where
            Self: crate::internal::CombineBy<R, crate::internal::OpAdd>,
        {
            type Output = <Self as crate::internal::CombineBy<R, crate::internal::OpAdd>>::Output;
            #[inline]
            fn add(self, rhs: R) -> Self::Output {
                crate::internal::add(self, rhs)
            }
        }

        impl<R: crate::internal::Operand> ::core::ops::Sub<R> for #name
        where
            Self: crate::internal::CombineBy<R, crate::internal::OpSub>,
        {
            type Output = <Self as crate::internal::CombineBy<R, crate::internal::OpSub>>::Output;
            #[inline]
            fn sub(self, rhs: R) -> Self::Output {
                crate::internal::sub(self, rhs)
            }
        }

        impl<R: crate::internal::Operand> ::core::ops::Rem<R> for #name
        where
            Self: crate::internal::CombineBy<R, crate::internal::OpRem>,
        {
            type Output = <Self as crate::internal::CombineBy<R, crate::internal::OpRem>>::Output;
            #[inline]
            fn rem(self, rhs: R) -> Self::Output {
                crate::internal::rem(self, rhs)
            }
        }

        impl ::core::ops::Neg for #name {
            type Output = Self;
            #[inline]
            fn neg(self) -> Self {
                Self(-self.0)
            }
        }

        impl ::core::ops::AddAssign for #name {
            #[inline]
            fn add_assign(&mut self, rhs: Self) {
                self.0 += rhs.0;
            }
        }

        impl ::core::ops::SubAssign for #name {
            #[inline]
            fn sub_assign(&mut self, rhs: Self) {
                self.0 -= rhs.0;
            }
        }

        impl ::core::ops::MulAssign<f32> for #name {
            #[inline]
            fn mul_assign(&mut self, rhs: f32) {
                self.0 *= rhs;
            }
        }

        impl ::core::ops::DivAssign<f32> for #name {
            #[inline]
            fn div_assign(&mut self, rhs: f32) {
                self.0 /= rhs;
            }
        }

        impl<R: crate::internal::Operand> ::core::ops::Mul<R> for #name
        where
            Self: crate::internal::MulBy<R>,
        {
            type Output = <Self as crate::internal::MulBy<R>>::Output;
            #[inline]
            fn mul(self, rhs: R) -> Self::Output {
                crate::internal::mul(self, rhs)
            }
        }

        impl<R: crate::internal::Operand> ::core::ops::Div<R> for #name
        where
            Self: crate::internal::DivBy<R>,
        {
            type Output = <Self as crate::internal::DivBy<R>>::Output;
            #[inline]
            fn div(self, rhs: R) -> Self::Output {
                crate::internal::div(self, rhs)
            }
        }

        // `f32` on the left goes through the same lookups (`2.0 * x` is `x`'s unit).
        impl ::core::ops::Add<#name> for f32 {
            type Output = <f32 as crate::internal::CombineBy<#name, crate::internal::OpAdd>>::Output;
            #[inline]
            fn add(self, rhs: #name) -> Self::Output {
                crate::internal::add(self, rhs)
            }
        }

        impl ::core::ops::Sub<#name> for f32 {
            type Output = <f32 as crate::internal::CombineBy<#name, crate::internal::OpSub>>::Output;
            #[inline]
            fn sub(self, rhs: #name) -> Self::Output {
                crate::internal::sub(self, rhs)
            }
        }

        impl ::core::ops::Rem<#name> for f32 {
            type Output = <f32 as crate::internal::CombineBy<#name, crate::internal::OpRem>>::Output;
            #[inline]
            fn rem(self, rhs: #name) -> Self::Output {
                crate::internal::rem(self, rhs)
            }
        }

        impl ::core::ops::Mul<#name> for f32 {
            type Output = <f32 as crate::internal::MulBy<#name>>::Output;
            #[inline]
            fn mul(self, rhs: #name) -> Self::Output {
                crate::internal::mul(self, rhs)
            }
        }

        impl ::core::ops::Div<#name> for f32 {
            type Output = <f32 as crate::internal::DivBy<#name>>::Output;
            #[inline]
            fn div(self, rhs: #name) -> Self::Output {
                crate::internal::div(self, rhs)
            }
        }

        impl ::core::iter::Sum for #name {
            fn sum<I: ::core::iter::Iterator<Item = Self>>(iter: I) -> Self {
                iter.fold(Self::ZERO, |acc, v| Self(acc.0 + v.0))
            }
        }

        impl<'a> ::core::iter::Sum<&'a #name> for #name {
            fn sum<I: ::core::iter::Iterator<Item = &'a Self>>(iter: I) -> Self {
                iter.fold(Self::ZERO, |acc, v| Self(acc.0 + v.0))
            }
        }

        impl ::core::fmt::Display for #name {
            /// Formats as `<value> <symbol>`. Format options (`{:.2}`) apply to the value.
            fn fmt(&self, f: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
                ::core::fmt::Display::fmt(&self.0, f)?;
                f.write_str(#suffix)
            }
        }

        impl crate::Unit for #name { }

        #[cfg(feature = "defmt")]
        impl ::defmt::Format for #name {
            fn format(&self, f: ::defmt::Formatter<'_>) {
                ::defmt::write!(f, "{=f32} {=str}", self.0, #symbol);
            }
        }
    }
}
