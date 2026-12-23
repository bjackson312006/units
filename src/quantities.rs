//! Every quantity, unit and relation in the crate.
//!
//! To add a unit, quantity or relation, edit the list below. The syntax is
//! documented on `units_macro::quantities!` (`units-macro/src/lib.rs`). In
//! short:
//!
//! - `Name "symbol";` is the quantity's coherent SI unit.
//! - `Name "symbol" = <expr in x>;` defines a unit by its value in that SI
//!   unit, where `x` is the stored value. Numbers are read exactly.
//! - `, prefixes: all` or `, prefixes: [milli, kilo]` adds SI-prefixed units.
//! - `relation C = A * B;` (or `A / B`) makes `A * B`, `B * A`, `C / A` and
//!   `C / B` work, with the result type computed from the operands' units.
//!
//! A unit whose scale is an exact power of ten multiplies automatically with
//! every other power-of-ten unit. Other units multiply automatically when the
//! exact product is the scale of some declared unit (`Miles / Hours` gives
//! `MilesPerHour`), and otherwise need a conversion (`.into_<unit>()`) first.

units_macro::quantities! {
    /// Electric potential difference.
    quantity Voltage {
        Volts "V", prefixes: all;
    }

    /// Electric current.
    quantity Current {
        Amps "A", prefixes: all;
    }

    /// Electrical resistance.
    quantity Resistance {
        Ohms "Ω", prefixes: all;
    }

    /// Power.
    quantity Power {
        Watts "W", prefixes: all;
    }

    /// Duration.
    quantity Time {
        Seconds "s", prefixes: all;
        Hours "h" = x * 3600;
    }

    /// Electric charge.
    quantity Charge {
        Coulombs "C", prefixes: all;
        AmpHours "Ah" = x * 3600, prefixes: [milli];
    }

    /// Thermodynamic temperature.
    quantity Temperature {
        Kelvin "K", prefixes: all;
        Celsius "°C" = x + 273.15, prefixes: all;
        Fahrenheit "°F" = (x + 459.67) * 5 / 9;
    }

    /// Length.
    quantity Length {
        Meters "m", prefixes: all;
        Feet "ft" = x * 0.3048;
        Miles "mi" = x * 1609.344;
    }

    /// Area.
    quantity Area {
        SquareMeters "m²";
        SquareKilometers "km²" = x * 1e6;
        SquareCentimeters "cm²" = x * 1e-4;
        SquareMillimeters "mm²" = x * 1e-6;
        SquareFeet "ft²" = x * 0.09290304;
    }

    /// Speed.
    quantity Speed {
        MetersPerSecond "m/s";
        KilometersPerHour "km/h" = x / 3.6;
        MilesPerHour "mph" = x * 0.44704;
    }

    relation Voltage = Current * Resistance;
    relation Power = Voltage * Current;
    relation Charge = Current * Time;
    relation Area = Length * Length;
    relation Speed = Length / Time;
}
