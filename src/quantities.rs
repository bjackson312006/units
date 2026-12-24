//! PLACE WHERE WE DEFINE ALL THE UNITS!
//! 
//! To add a unit, quantity, or relation, you can edit the list below. The syntax is documented on the proc macro.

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
        AmpHours "Ah" = x * 3600, prefixes: [atto, femto, pico, nano, micro, milli, centi, deci, deca, hecto, kilo, mega, giga, tera, peta];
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
