//! Code generator for the `units` crate. Not meant to be used anywhere else.
//!
//! [`quantities!`] reads every quantity, unit and relation of the crate in one
//! place. It can then do the work a `macro_rules!` macro can't:
//!
//! - Build prefixed names (`Volts` + `milli` → `Millivolts`, `mV`).
//! - Evaluate unit definitions like `(x + 459.67) * 5 / 9` exactly, as
//!   rationals, and decide whether a unit is a plain power of ten (`Exp<E>`)
//!   or needs its own scale marker.
//! - Generate the scale multiplication table for exactly the scales in use,
//!   including non-decimal products (`Miles / Hours` → `MilesPerHour`).
//! - Expand each relation (`Voltage = Current * Resistance`) into all four
//!   dimension rules.
//! - Write the rustdoc for every type.
//! - Reject mistakes (unknown prefix, two units with the same scale,
//!   conflicting relations) with an error at the offending token.

mod emit;
mod model;
mod parse;
mod rational;

use proc_macro::TokenStream;

/// Declares the quantities, units and relations of the `units` crate.
///
/// Must be invoked exactly once, inside the `units` crate. The generated code
/// refers to `crate::internal`.
///
/// # Syntax
///
/// ```text
/// /// Doc comment for the quantity (goes on its dimension marker).
/// quantity Voltage {
///     /// Optional extra docs for this unit.
///     Volts "V", prefixes: all;                    // factor 1: the coherent SI unit
/// }
/// quantity Length {
///     Meters "m", prefixes: [kilo, centi, milli];  // only these prefixes
///     Feet "ft" = x * 0.3048;                      // SI value = x * 0.3048, x = stored value
/// }
/// quantity Temperature {
///     Kelvin "K";
///     Fahrenheit "°F" = (x + 459.67) * 5 / 9;      // affine units are fine too
/// }
/// relation Voltage = Current * Resistance;         // or `A / B`
/// ```
///
/// A unit's definition is an expression in `x`, the stored value, giving the
/// value in the quantity's coherent SI unit. It may use `x`, number literals,
/// `+ - * /` and parentheses, and must be linear in `x`. Numbers are read
/// exactly as decimals, so `0.3048` is exactly 3048/10000. Without a
/// definition, a unit is `x`, i.e. the coherent SI unit itself.
///
/// `prefixes:` adds one unit per SI prefix (`all`, or a list such as
/// `[milli, micro]`). The prefixed name is the prefix followed by the unit
/// name (`Kilo` + `ohms` → `Kiloohms`), and the symbol is the prefix symbol
/// followed by the unit symbol (`k` + `Ω` → `kΩ`).
///
/// Prefixes work on units with an offset too. The prefix scales the stored
/// value and the offset stays as declared, so `Celsius "°C" = x + 273.15,
/// prefixes: [milli]` gives `Millicelsius`, with K = x × 10⁻³ + 273.15.
#[proc_macro]
pub fn quantities(input: TokenStream) -> TokenStream {
    let input = syn::parse_macro_input!(input as parse::Input);
    match model::Model::build(input) {
        Ok(model) => emit::emit(&model).into(),
        Err(e) => e.to_compile_error().into(),
    }
}
