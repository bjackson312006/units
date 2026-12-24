//! This crate handles the codegen for the `units` crate. It isn't meant to be used anywhere else. It basically
//! just provides a big proc macro ([`quantities!`]) that lets you define quantities and relations. Reference the docs on the
//! [`quantities!`] macro for specific syntax.

mod emit;
mod model;
mod parse;
mod rational;

use proc_macro::TokenStream;

/// This is a macro that allows you to declare the quantities, units, and relations for the `units` crate. Obviously, it is only meant to be used inside the `units` crate and will not work
/// elsewhere. It must only be invoked once.
/// 
/// # Syntax
/// ```text
/// /// Doc comment for the quantity (goes on its dimension marker).
/// quantity Voltage {
///     /// Optional extra docs for this unit.
///     Volts "V", prefixes: all;                    // Normal SI unit. <Unit Name>, <Symbol>, <Prefixes to generate>
/// }
/// quantity Length {
///     Meters "m", prefixes: [kilo, centi, milli];  // Normal SI unit, but only generate a subset of prefixes
///     Feet "ft" = x * 0.3048;                      // We can define non-SI units with the snytax "SI Value = x * <conversion factor>". This line specifically means "Meters = Feet * 0.3048".
///                                                  // The macro infers that `Meters` is the SI unit because it does not have a `= ...` definition.
/// }
/// quantity Temperature {
///     Kelvin "K", prefixes: all;
///     Celsius "°C" = x + 273.15, prefixes: all;    // Affine units can be defined as well. You can also use `prefixes` with units that have `= ...` definitions.
///     Fahrenheit "°F" = (x + 459.67) * 5 / 9;
/// }
/// 
/// // You can define relations between quantities. This allows the type system to map the correct units onto the results of certain operations.
/// relation Voltage = Current * Resistance;
/// relation Power = Voltage * Current;
/// relation Charge = Current * Time;
/// relation Area = Length * Length;
/// relation Speed = Length / Time;
/// ```
/// 
/// Here is a full example of how the macro could be used:
/// ```rust,no_run
/// units_macro::quantities! {
///     /// Electric potential difference.
///     quantity Voltage {
///         Volts "V", prefixes: all;
///     }
///
///    /// Electric current.
///     quantity Current {
///         Amps "A", prefixes: all;
///     }
///
///     /// Electrical resistance.
///     quantity Resistance {
///         Ohms "Ω", prefixes: all;
///    }
///
///     /// Power.
///     quantity Power {
///         Watts "W", prefixes: all;
///     }
///
///     /// Duration.
///     quantity Time {
///         Seconds "s", prefixes: all;
///         Hours "h" = x * 3600;
///     }
///
///     /// Electric charge.
///     quantity Charge {
///         Coulombs "C", prefixes: all;
///         AmpHours "Ah" = x * 3600, prefixes: [milli];
///     }
///
///     /// Thermodynamic temperature.
///     quantity Temperature {
///         Kelvin "K", prefixes: all;
///         Celsius "°C" = x + 273.15, prefixes: all;
///         Fahrenheit "°F" = (x + 459.67) * 5 / 9;
///     }
///
///     /// Length.
///     quantity Length {
///         Meters "m", prefixes: all;
///         Feet "ft" = x * 0.3048;
///         Miles "mi" = x * 1609.344;
///     }
///
///     /// Area.
///     quantity Area {
///         SquareMeters "m²";
///         SquareKilometers "km²" = x * 1e6;
///         SquareCentimeters "cm²" = x * 1e-4;
///         SquareMillimeters "mm²" = x * 1e-6;
///         SquareFeet "ft²" = x * 0.09290304;
///     }
///
///     /// Speed.
///     quantity Speed {
///         MetersPerSecond "m/s";
///         KilometersPerHour "km/h" = x / 3.6;
///         MilesPerHour "mph" = x * 0.44704;
///     }
///
///     relation Voltage = Current * Resistance;
///     relation Power = Voltage * Current;
///     relation Charge = Current * Time;
///     relation Area = Length * Length;
///     relation Speed = Length / Time;
/// }
/// ```
#[proc_macro]
pub fn quantities(input: TokenStream) -> TokenStream {
    let input = syn::parse_macro_input!(input as parse::Input);
    match model::Model::build(input) {
        Ok(model) => emit::emit(&model).into(),
        Err(e) => e.to_compile_error().into(),
    }
}
