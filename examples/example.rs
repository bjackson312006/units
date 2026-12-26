//! Example that shows how the crate can be used.
//! 
//! ```text
//! cargo run -p units --example tour --target x86_64-unknown-linux-gnu
//! ```
//! 

use units::*;

fn main() {
    // Test different relations.
    let v = Microamps::new(12.0) * Kiloohms::new(13.0);
    let p = Volts::new(10.2) * Microamps::new(12.49);
    let i = Millivolts::new(12.0) / Ohms::new(0.0);
    println!("{v}, {p}, {i}");

    // You can do this using the `F32Ext` typer methods instead of `::new()` if you prefer.
    let v = 12.0.microamps() * 13.0.kiloohms();
    let p = 10.2.volts() * 12.49.microamps();
    let i = 12.0.millivolts() / 0.0.ohms();
    println!("{v}, {p}, {i}");

    // You can add units.
    let t1 = Celsius::new(12.1) + Celsius::new(0.5);
    let t2 = Celsius::new(4.5) - Celsius::new(10.0);
    println!("{t1}, {t2}");

    // You can multiply units by scalars.
    let v1 = Volts::new(12.11) * 0.25;
    println!("{v1}");

    // You can calculate ratios/percentages.
    let ratio = Feet::new(10.0) / Feet::new(25.0);
    println!("{ratio}");

    // Most implrtantly, you can do lots of unit conversions.
    let s1 = Meters::new(10.0) / Seconds::new(15.0);
    let s2 = s1.into_miles_per_hour();
    let s3 = s1.into_kilometers_per_hour();
    println!("{s1}, {s2}, {s3}");

    // You can do all of this stuff in const.
    const UNIT_RES: OhmsPerMillimeter = const {
        const fn copper_thickness(weight: OuncesPerSquareFoot) -> Micrometers { Micrometers::new(34.8).mul(weight.div(OuncesPerSquareFoot::new(1.0))) }
        const fn copper_resistivity(temp: Celsius) -> OhmMeters { 
            const T_20: Celsius = Celsius::new(20.0);
            const P_20: OhmMeters = OhmMeters::new(1.724e-8);
            const ALPHA: f32 = 0.00393;
            P_20.mul(1.0 + ALPHA * temp.sub(T_20).into_f32())
        }

        const TRACE_WIDTH: Millimeters = Millimeters::new(0.71);
        const COPPER_AREADENSITY: OuncesPerSquareFoot = OuncesPerSquareFoot::new(0.5);
        const AREA: SquareMicrometers = copper_thickness(COPPER_AREADENSITY).mul(TRACE_WIDTH.into_micrometers());
        let topm = copper_resistivity(Celsius::new(20.0)).div(AREA);
        topm.into_ohms_per_millimeter()
    };
    println!("{UNIT_RES}");
}