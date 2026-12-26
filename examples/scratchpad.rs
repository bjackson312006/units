//! Random junk for testing.
//! 
//! ```text
//! cargo run -p units --example tour --target x86_64-unknown-linux-gnu
//! ```
//! 

#![allow(unused)]

use units::*;

#[unsafe(no_mangle)]
fn do_thing(i: Milliamps, r: Kiloohms) -> impl Unit {
    i * r
}

fn main() {
    //let v = do_thing(Milliamps::new(121.3), Kiloohms::new(19.0));

    let v = Microamps::new(12.0) * Kiloohms::new(13.0);

    let c1 = Microamps::new(1312.324) * 13.24;

    let t2 = Celsius::new(30.0);

    let mut t = Celsius::new(30.0) + Celsius::new(20.0);

    let ft = Feet::new(15.3);
    let miles = Miles::new(124.2);
    let sqft = ft * miles.into_feet();
    let f = Fahrenheit::new(10.23) + Celsius::new(135.35).into_fahrenheit();
    let v = ft.as_miles() * 2.0;

    let v2 = Kiloamps::new(12.0) * Hectoohms::new(123.43);

    let v3 = (Microvolts::new(13.0) + Millivolts::new(124.3)).into_f32();

    let v4: UnknownUnit<dim::Current, unknown::ops::Add<scale::ExpNeg<6>, scale::ExpNeg<3>>>= Microamps::new(13.0) + Milliamps::new(35.0);

    let v5 = Microvolts::new(1425.4) % Microvolts::new(13353.4);

    let r = Celsius::new(10.0) / Celsius::new(5.0);
    println!("{f}");
}