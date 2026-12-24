//! Code generation.

use std::cmp::Ordering;
use std::collections::{BTreeSet, HashMap, HashSet};

use proc_macro2::{Ident, TokenStream};
use quote::{format_ident, quote};

use crate::model::{Model, ScaleRef, Unit};
use crate::parse::Op;
use crate::rational::Rational;

pub fn emit(m: &Model) -> TokenStream {
    let by_scale: Vec<Vec<usize>> = (0..m.quantities.len())
        .map(|qi| units_by_scale(m, qi))
        .collect();
    let dims = (0..m.quantities.len()).map(|qi| dim_tokens(m, qi));
    let traits = (0..m.quantities.len()).map(|qi| quantity_trait_tokens(m, qi, &by_scale[qi]));
    let markers = (0..m.markers.len()).map(|i| marker_tokens(m, i));
    let units = m
        .units
        .iter()
        .map(|u| unit_tokens(m, u, &by_scale[u.quantity]));
    let dim_table = dim_table_tokens(m);
    let scale_table = scale_table_tokens(m);
    let named_fallbacks = named_fallback_tokens(m);

    quote! {
        /// Dimension markers, one per quantity.
        ///
        /// You never use these directly. They decide what multiplying or
        /// dividing two units produces, so they show up in error messages, and
        /// each one's docs list its units and relations.
        pub mod dim {
            pub use crate::internal::{Dimension, Scalar};
            #(#dims)*
        }

        /// Scale markers: how a stored value relates to its quantity's coherent
        /// SI unit.
        ///
        /// [`Exp<E>`](Exp) is exactly `10^E` and [`ExpNeg<E>`](ExpNeg) is
        /// exactly `10^-E` (`ExpNeg<3>` is milli). Every other scale gets a
        /// marker named after the first unit that uses it. Like the dimension
        /// markers, they only show up in error messages.
        pub mod scale {
            pub use crate::internal::{Exp, ExpNeg, Scale};
            #(#markers)*
        }

        #(#traits)*
        #(#units)*
        #dim_table
        #scale_table
        #named_fallbacks
    }
}

// The three lookup tables are total over the operands (every unit, and `f32`),
// so every operator compiles; see `src/internal.rs`. What isn't declared
// resolves to `Product`/`Quotient`/`Sum`/`Difference`/`Remainder` and then to an
// `UnknownUnit`.

/// Every operand quantity: `Scalar` (`None`, for `f32`) and each declared one.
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

/// `MulDimension`, `DivDimension` and `CombineDim` for every pair of operand quantities.
/// `X op Scalar` and `X + X` are generic impls in `internal.rs`.
fn dim_table_tokens(m: &Model) -> TokenStream {
    let rules: HashMap<(Op, usize, usize), Option<usize>> = m
        .dim_rules
        .iter()
        .map(|r| ((r.op, r.lhs, r.rhs), r.out))
        .collect();
    let mut out = TokenStream::new();
    for l in operand_dims(m) {
        for r in operand_dims(m) {
            let (lp, rp) = (dim_path(m, l), dim_path(m, r));
            if let Some(b) = r {
                let (mul, div) = match l {
                    // `f32 * Volts` is volts; `f32 / Volts` has no quantity.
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

/// `MulScale`, `DivScale` and `CombineScale` for every pair of operand scales.
/// `S + S` is a generic impl in `internal.rs`.
fn scale_table_tokens(m: &Model) -> TokenStream {
    let rows: HashMap<(Op, ScaleRef, ScaleRef), ScaleRef> = m
        .scale_rows
        .iter()
        .map(|r| ((r.op, r.lhs, r.rhs), r.out))
        .collect();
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

fn named_fallback_tokens(m: &Model) -> TokenStream {
    let mut scales: BTreeSet<ScaleRef> = m.operand_scales.iter().copied().collect();
    scales.extend(m.scale_rows.iter().map(|r| r.out));
    let declared: HashSet<(usize, ScaleRef)> =
        m.units.iter().map(|u| (u.quantity, u.scale)).collect();
    let mut out = TokenStream::new();
    for q in operand_dims(m) {
        let d = dim_path(m, q);
        for &s in &scales {
            let taken = match q {
                Some(q) => declared.contains(&(q, s)),
                // `Scalar` at `Exp<0>` is `f32`, in `internal.rs`.
                None => s == ScaleRef::Exp(0),
            };
            if !taken {
                let sp = scale_path(m, s);
                out.extend(quote! {
                    impl crate::internal::Named<#sp> for #d {
                        type T = crate::unknown::UnknownUnit<#d, #sp>;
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

/// The units of quantity `qi`, largest first (`Exavolts` … `Volts` …
/// `Attovolts`), which is the order their conversion methods are listed in.
/// Units with the same factor (`Kelvin`, `Celsius`) keep declaration order.
fn units_by_scale(m: &Model, qi: usize) -> Vec<usize> {
    let mut units = m.quantities[qi].units.clone();
    units.sort_by(|&a, &b| {
        // Factors are positive, so `b / a < 1` means `a` is larger.
        match m.units[b].factor.div(m.units[a].factor) {
            Some(r) => r.num.cmp(&r.den),
            None => Ordering::Equal,
        }
    });
    units
}

/// `MilliampHours` → `milliamp_hours`, for `as_milliamp_hours()`.
fn snake(name: &Ident) -> String {
    words(&name.to_string()).replace(' ', "_")
}

/// `as_millivolts` and `into_millivolts`.
fn conversion_names(u: &Unit) -> (Ident, Ident) {
    let snake = snake(&u.name);
    (
        format_ident!("as_{snake}"),
        format_ident!("into_{snake}"),
    )
}

/// The doc line of a conversion to `u`.
fn conversion_doc(u: &Unit) -> String {
    let factor = u.factor.describe();
    if factor == "1" {
        format!("Converts to [`{0}`](crate::{0}) (`{1}`).", u.name, u.symbol)
    } else {
        format!("Converts to [`{0}`](crate::{0}) (`{1}`, aka {2}⋅{3}).", u.name, u.symbol, u.base, factor)
    }
}

/// The body and docs of a conversion method from `from` to `to`: the
/// arithmetic, written out, such as `Volts(self.0 / 1000.0)`.
fn conversion_body(from: &Unit, to: &Unit) -> (TokenStream, String) {
    let ty = &to.name;
    match conversion_expr(from, to, quote!(self.0)) {
        Ok((expr, text)) => (
            quote!(#ty(#expr)),
            format!(
                "{}\n\nComputes `{text}`, where `x` is the stored value.",
                conversion_doc(to)
            ),
        ),
        Err(msg) => (quote!(::core::compile_error!(#msg)), msg),
    }
}

/// The arithmetic that converts `x`, a value stored in `from`, to `to`: as
/// tokens, and as text for the docs (`x / 1000.0`, `(x - 32.0) * 0.5555556`).
///
/// The conversion is `y = x × k + b`. Two choices keep its rounding small:
///
/// - **Divide or multiply.** Converting to a larger unit by an exact integer
///   `n` divides by `n`: an exact divisor rounds once (5280 ft is exactly
///   1 mi), while multiplying by an inexact `1/n` would round twice. Every
///   other factor multiplies, and a factor of exactly 1 is left out.
/// - **Where the offset goes.** `x × k + b` rounds `x × k` and then adds `b`,
///   which cancels badly when the result is near zero (32 °F as °C:
///   `x * 0.5555556 - 17.777779` turns 33 °F into `0.55555534` instead of
///   `0.5555556`). So when the source value that maps to zero, `x0 = −b / k`,
///   is exactly an `f32`, the offset is subtracted first instead:
///   `(x - 32.0) * 0.5555556`. That subtraction is exact for ordinary values,
///   leaving a single rounding, and `x0` converts to exactly zero. Otherwise
///   (`x0` is inexact, as for °C → °F) it stays `x * 1.8 + 32.0`.
///
/// Each constant is the correctly rounded `f32` of the exact value, so the
/// run-time work is one subtract or add and one multiply or divide at most.
fn conversion_expr(
    from: &Unit,
    to: &Unit,
    x: TokenStream,
) -> Result<(TokenStream, String), String> {
    let fail = |what: &str| {
        format!(
            "converting `{}` to `{}`: the {what} doesn't fit in the exact arithmetic or in an `f32`",
            from.name, to.name
        )
    };
    // SI value = x × F + O, so in `to`: x × Ff/Ft + (Of − Ot)/Ft.
    let k = from.factor.div(to.factor).ok_or_else(|| fail("factor"))?;
    let offset = from
        .offset
        .sub(to.offset)
        .and_then(|o| o.div(to.factor))
        .ok_or_else(|| fail("offset"))?;
    // With k = 1 both forms are the same single add.
    let shift = if offset.is_zero() || k == Rational::ONE {
        None
    } else {
        offset
            .neg()
            .and_then(|minus_b| minus_b.div(k))
            .filter(|x0| x0.exact_f32().is_some())
    };

    // `+ c` or `- c` for a nonzero constant, as tokens and text.
    let signed = |value: Rational| -> Result<(TokenStream, String), String> {
        let magnitude = Rational { num: value.num.abs(), den: value.den };
        let (lit, lit_text) = f32_literal(magnitude).ok_or_else(|| fail("offset"))?;
        Ok(if value.num < 0 {
            (quote!(- #lit), format!("- {lit_text}"))
        } else {
            (quote!(+ #lit), format!("+ {lit_text}"))
        })
    };

    let (mut tokens, mut text) = (x, String::from("x"));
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

/// A correctly rounded `f32` literal for a positive `r`, in its shortest form
/// (`1000.0`, `1.609344`, `1e-5`), and that text. `None` if it overflows or
/// underflows `f32`.
fn f32_literal(r: Rational) -> Option<(TokenStream, String)> {
    let value = r.to_f32();
    if !value.is_finite() || value == 0.0 {
        return None;
    }
    // `{:?}` is the shortest text that parses back to exactly `value`.
    let text = format!("{value:?}");
    let lit = syn::LitFloat::new(&text, proc_macro2::Span::call_site());
    Some((quote!(#lit), text))
}

/// `pub trait Voltage`: implemented by every unit of the quantity, with one
/// `as_*` and one `into_*` method per unit, and `Into` each unit as a
/// supertrait.
fn quantity_trait_tokens(m: &Model, qi: usize, units: &[usize]) -> TokenStream {
    let q = &m.quantities[qi];
    let name = &q.name;
    let attrs = &q.attrs;
    let quantity_words = words(&name.to_string());
    let doc = format!(
        "\n\nImplemented by every {quantity_words} unit, so generic code can accept any of them.\n\n\
         There is one `as_*` (copying) and one `into_*` (consuming) method per {quantity_words} \
         unit, and `Into` every {quantity_words} unit is guaranteed. The unit types also have \
         the conversions as inherent `const fn`s, which these methods delegate to; call those \
         directly in `const` code. The units are listed on \
         [`dim::{name}`](crate::dim::{name})."
    );
    let unit_names = units.iter().map(|&ui| &m.units[ui].name);
    let as_fns = units.iter().map(|&ui| {
        let target = &m.units[ui];
        let (as_name, _) = conversion_names(target);
        let (ty, doc) = (&target.name, conversion_doc(target));
        quote! {
            #[doc = #doc]
            fn #as_name(&self) -> #ty;
        }
    });
    let into_fns = units.iter().map(|&ui| {
        let target = &m.units[ui];
        let (_, into_name) = conversion_names(target);
        let (ty, doc) = (&target.name, conversion_doc(target));
        quote! {
            #[doc = #doc]
            fn #into_name(self) -> #ty;
        }
    });
    quote! {
        #(#attrs)*
        #[doc = #doc]
        pub trait #name: #(::core::convert::Into<#unit_names>)+* {
            #(#as_fns)*
            #(#into_fns)*
        }
    }
}

fn scale_path(m: &Model, s: ScaleRef) -> TokenStream {
    match s {
        ScaleRef::Exp(e) => {
            // A bare non-negative literal: rust-analyzer can't evaluate a
            // negative const argument or a `{ ... }` block on 32-bit targets.
            // See `ExpNeg` in `src/internal.rs`.
            let abs = proc_macro2::Literal::u8_unsuffixed(e.unsigned_abs());
            if e < 0 {
                quote!(crate::internal::ExpNeg<#abs>)
            } else {
                quote!(crate::internal::Exp<#abs>)
            }
        }
        ScaleRef::Marker(i) => {
            let name = &m.markers[i].name;
            quote!(scale::#name)
        }
    }
}

/// `MilliampHours` → `milliamp hours`.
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

fn unit_link(u: &Unit) -> String {
    format!("[`{0}`](crate::{0})", u.name)
}

/// One line saying what a unit is, relative to its quantity's SI unit.
fn definition(m: &Model, u: &Unit) -> String {
    let quantity = &m.quantities[u.quantity];
    let base = quantity.base.map(|b| &m.units[b]);
    match (base, &u.def_text) {
        (Some(b), _) if std::ptr::eq(b, u) => "coherent SI unit".to_owned(),
        (Some(b), Some(def)) => format!("{} = {def}, x in {}", b.symbol, u.symbol),
        (Some(b), None) if !u.offset.is_zero() => format!(
            "{} = x × {} + {}, x in {}",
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
            format!("SI value = x × {}{offset}", u.factor.describe())
        }
    }
}

fn dim_tokens(m: &Model, qi: usize) -> TokenStream {
    let q = &m.quantities[qi];
    let name = &q.name;
    let attrs = &q.attrs;
    let mut doc = format!(
        "\n\nDimension marker for {}. It only shows up in error messages; use the unit types, \
         or the [`{name}`](crate::{name}) trait to accept any of them.\n\n\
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
        "; not for units with an offset, like °C"
    } else {
        ""
    };
    doc += &format!("- `{name} / {name} = f32` (a ratio of two values in the same unit{except})\n");
    quote! {
        #(#attrs)*
        #[doc = #doc]
        pub struct #name;
        impl crate::internal::sealed::Sealed for #name {}
        impl crate::internal::Dimension for #name {}
    }
}

fn marker_tokens(m: &Model, i: usize) -> TokenStream {
    let marker = &m.markers[i];
    let name = &marker.name;
    let users: Vec<String> = marker
        .units
        .iter()
        .map(|&u| unit_link(&m.units[u]))
        .collect();
    let offset = if marker.offset.is_zero() {
        String::new()
    } else {
        format!(" + {}", marker.offset.describe())
    };
    let doc = format!(
        "Scale of {}: value in SI units = stored × {}{offset}.",
        users.join(", "),
        marker.factor.describe()
    );
    quote! {
        #[doc = #doc]
        pub struct #name;
        impl crate::internal::sealed::Sealed for #name {}
        impl crate::internal::Scale for #name {}
    }
}

/// One unit type with its methods and impls. `siblings` is every unit of the
/// same quantity (including `u`), largest first.
fn unit_tokens(m: &Model, u: &Unit, siblings: &[usize]) -> TokenStream {
    let name = &u.name;
    let quantity = &m.quantities[u.quantity];
    let dim = &quantity.name;
    let scale = scale_path(m, u.scale);
    let symbol = &u.symbol;
    let suffix = format!(" {symbol}");
    let attrs = &u.attrs;
    let plural = words(&name.to_string());
    let quantity_words = words(&dim.to_string());

    let doc = format!(
        "Represents an `f32` in units of {plural}.\n\n\
         This type is just an `f32`, but with stronger typing and built-in conversion methods. You can 
         use it in arithmetic with other unit types. The type system will output the correct resulting
         type of an operation. However, if an operation doesn't have a resulting strong-type, the result
         will be an [`UnknownUnit`](crate::UnknownUnit), whose raw `f32` you only get by acknowledging it with `into_f32()`.\n\n# Note\nNo conversions will ever be performed implicitly/under-the-hood for this
         type. You must explicitly call a conversion method if you want to make a conversion. Again, this type
         should just be thought of as an `f32`.",
    );
    let zero_doc = format!("Zero {plural}.");
    let new_doc = format!("Types `value` as {plural}.\n\n# Parameters\n* `value` - Raw `f32`. Should be in {plural}.");
    let raw_doc = format!("Gets the raw `f32` value (in {plural}).\n\nThis does not perform any conversions, since this type is just an `f32` wrapper.");

    let others: Vec<&Unit> = siblings
        .iter()
        .map(|&i| &m.units[i])
        .filter(|o| !std::ptr::eq(*o, u))
        .collect();
    let as_methods = others.iter().map(|target| {
        let (as_name, _) = conversion_names(target);
        let ty = &target.name;
        let (body, doc) = conversion_body(u, target);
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
        let (body, doc) = conversion_body(u, target);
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
            ///
            /// The same unit gives the same unit; anything else gives an
            /// [`UnknownUnit`](crate::UnknownUnit).
            #[inline]
            #[must_use]
            pub const fn add<R: crate::internal::UnitInternal>(self, rhs: R) -> <Self as crate::internal::CombineBy<R, crate::internal::OpAdd>>::Output
            where
                Self: crate::internal::CombineBy<R, crate::internal::OpAdd>,
            {
                crate::internal::add(self, rhs)
            }

            /// `self - rhs` but usable in `const`. `rhs` can be any unit or a plain `f32`.
            ///
            /// The same unit gives the same unit; anything else gives an
            /// [`UnknownUnit`](crate::UnknownUnit).
            #[inline]
            #[must_use]
            pub const fn sub<R: crate::internal::UnitInternal>(self, rhs: R) -> <Self as crate::internal::CombineBy<R, crate::internal::OpSub>>::Output
            where
                Self: crate::internal::CombineBy<R, crate::internal::OpSub>,
            {
                crate::internal::sub(self, rhs)
            }

            /// `self % rhs` but usable in `const`. `rhs` can be any unit or a plain `f32`.
            ///
            /// The same unit gives the same unit; anything else gives an
            /// [`UnknownUnit`](crate::UnknownUnit).
            #[inline]
            #[must_use]
            pub const fn rem<R: crate::internal::UnitInternal>(self, rhs: R) -> <Self as crate::internal::CombineBy<R, crate::internal::OpRem>>::Output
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
            ///
            /// The resulting type will be whatever unit results from this operation, or an
            /// [`UnknownUnit`](crate::UnknownUnit) if no unit fits.
            #[inline]
            #[must_use]
            pub const fn mul<R: crate::internal::UnitInternal>(self, rhs: R) -> <Self as crate::internal::MulBy<R>>::Output
            where
                Self: crate::internal::MulBy<R>,
            {
                crate::internal::mul(self, rhs)
            }

            /// `self / rhs` but usable in `const`.
            /// 
            /// # Parameters
            /// * `rhs` - Value to divide. Can be another unit or a plain `f32`.
            ///
            /// The resulting type will be whatever unit results from this operation, or an
            /// [`UnknownUnit`](crate::UnknownUnit) if no unit fits.
            #[inline]
            #[must_use]
            pub const fn div<R: crate::internal::UnitInternal>(self, rhs: R) -> <Self as crate::internal::DivBy<R>>::Output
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

        // Every operator takes any unit or `f32`. The same unit gives the same
        // unit (`+ - %`) and products/quotients give the unit that makes the raw
        // result correct; anything else gives an `UnknownUnit`.
        impl<R: crate::internal::UnitInternal> ::core::ops::Add<R> for #name
        where
            Self: crate::internal::CombineBy<R, crate::internal::OpAdd>,
        {
            type Output = <Self as crate::internal::CombineBy<R, crate::internal::OpAdd>>::Output;
            #[inline]
            fn add(self, rhs: R) -> Self::Output {
                crate::internal::add(self, rhs)
            }
        }

        impl<R: crate::internal::UnitInternal> ::core::ops::Sub<R> for #name
        where
            Self: crate::internal::CombineBy<R, crate::internal::OpSub>,
        {
            type Output = <Self as crate::internal::CombineBy<R, crate::internal::OpSub>>::Output;
            #[inline]
            fn sub(self, rhs: R) -> Self::Output {
                crate::internal::sub(self, rhs)
            }
        }

        impl<R: crate::internal::UnitInternal> ::core::ops::Rem<R> for #name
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

        impl<R: crate::internal::UnitInternal> ::core::ops::Mul<R> for #name
        where
            Self: crate::internal::MulBy<R>,
        {
            type Output = <Self as crate::internal::MulBy<R>>::Output;
            #[inline]
            fn mul(self, rhs: R) -> Self::Output {
                crate::internal::mul(self, rhs)
            }
        }

        impl<R: crate::internal::UnitInternal> ::core::ops::Div<R> for #name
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
