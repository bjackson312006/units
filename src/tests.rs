//! Testcases to make sure the crate works like it should.

extern crate std;
use std::format;
use crate::*;

/// Checks that `a` and `b` are approximately equal to each other.
fn close(a: f32, b: f32) -> bool { (a - b).abs() <= 1e-5 * b.abs().max(1.0) }

#[test]
fn ohms_law_is_exact_and_typed() {
    const V: Millivolts = Microamps::new(19.25).mul(Kiloohms::new(4.5));
    assert_eq!(V.as_f32(), 86.625);

    let i: Microamps = Millivolts::new(86.625) / Kiloohms::new(4.5);
    assert_eq!(i.as_f32(), 19.25);
    let r: Kiloohms = Millivolts::new(86.625) / Microamps::new(19.25);
    assert_eq!(r.as_f32(), 4.5);
    let v: Volts = Ohms::new(2.0) * Amps::new(3.0);
    assert_eq!(v.as_f32(), 6.0);
}

#[test]
fn power_and_charge() {
    let p: Microwatts = Millivolts::new(3700.0) * Milliamps::new(500.0);
    assert_eq!(p.as_f32(), 1_850_000.0);
    let i: Amps = Watts::new(10.0) / Volts::new(2.0);
    assert_eq!(i.as_f32(), 5.0);
    let q: Millicoulombs = Amps::new(12.0) * Milliseconds::new(10.0);
    assert_eq!(q.as_f32(), 120.0);
}

#[test]
fn same_unit_ops_are_plain_f32_ops() {
    let (a, b) = (Millivolts::new(240.0), Millivolts::new(100.0));
    assert_eq!((a + b).as_f32(), 340.0);
    assert_eq!((a - b).as_f32(), 140.0);
    assert_eq!((a % b).as_f32(), 40.0);
    assert_eq!((-a).as_f32(), -240.0);
    let doubled: Millivolts = a * 2.0;
    assert_eq!(doubled.as_f32(), 480.0);
    assert_eq!((2.0 * a).as_f32(), 480.0);
    let halved: Millivolts = a / 2.0;
    assert_eq!(halved.as_f32(), 120.0);

    let mut acc = Millivolts::ZERO;
    acc += a;
    acc -= b;
    acc *= 3.0;
    acc /= 2.0;
    assert_eq!(acc.as_f32(), 210.0);

    const SUM: Millivolts = Millivolts::new(1.0).add(Millivolts::new(2.0)).sub(Millivolts::new(0.5));
    assert_eq!(SUM.as_f32(), 2.5);
}

#[test]
fn same_unit_ratio_is_f32() {
    let r: f32 = Volts::new(3.0) / Volts::new(1.5);
    assert_eq!(r, 2.0);
    let r: f32 = Feet::new(6.0) / Feet::new(3.0);
    assert_eq!(r, 2.0);
}

#[test]
fn conversions_round_once() {
    assert_eq!(Millivolts::new(240.0).into_volts().as_f32(), 0.24);
    assert_eq!(Volts::new(3.7).into_millivolts().as_f32(), 3700.0);
    assert_eq!(Kilovolts::new(1.0).into_millivolts().as_f32(), 1.0e6);
    assert_eq!(Feet::new(5280.0).into_miles().as_f32(), 1.0);
    assert_eq!(Miles::new(1.0).into_feet().as_f32(), 5280.0);
    assert_eq!(Miles::new(1.0).into_kilometers().as_f32(), 1.609_344);
    assert_eq!(Hours::new(1.0).into_seconds().as_f32(), 3600.0);
    assert_eq!(MilesPerHour::new(1.0).into_meters_per_second().as_f32(), 0.447_04);
    assert_eq!(KilometersPerHour::new(36.0).into_meters_per_second().as_f32(), 10.0);

    const MV: Millivolts = Volts::new(3.7).into_millivolts();
    assert_eq!(MV.as_f32(), 3700.0);
}

#[test]
fn temperatures() {
    let t = Celsius::new(30.0) + Celsius::new(20.0);
    assert_eq!(t.as_f32(), 50.0);
    assert_eq!(t.as_kelvin().as_f32(), 323.15);
    assert_eq!(t.as_fahrenheit().as_f32(), 122.0);
    assert!(close(Fahrenheit::new(140.0).as_celsius().as_f32(), 60.0));
    assert!(close(Kelvin::new(0.0).as_fahrenheit().as_f32(), -459.67));
    assert_eq!(Kelvin::new(0.0).as_celsius().as_f32(), -273.15);
    assert_eq!(Millikelvin::new(1500.0).as_kelvin().as_f32(), 1.5);

    let avg = (Celsius::new(30.0) + Celsius::new(20.0)) / 2.0;
    assert_eq!(avg, Celsius::new(25.0));
    let temps = [Celsius::new(30.0), Celsius::new(20.0), Celsius::new(25.0)];
    assert_eq!(temps.iter().sum::<Celsius>() / 3.0, Celsius::new(25.0));
}

#[test]
fn non_decimal_products_resolve_to_declared_units() {
    let ah: AmpHours = Amps::new(2.0) * Hours::new(1.5);
    assert_eq!(ah.as_f32(), 3.0);
    let mah: MilliampHours = Milliamps::new(2500.0) * Hours::new(2.0);
    assert_eq!(mah.as_f32(), 5000.0);
    let mah: MilliampHours = Hours::new(2.0) * Milliamps::new(2500.0);
    assert_eq!(mah.as_f32(), 5000.0);
    let a: Amps = AmpHours::new(3.0) / Hours::new(1.5);
    assert_eq!(a.as_f32(), 2.0);
    let h: Hours = AmpHours::new(3.0) / Amps::new(2.0);
    assert_eq!(h.as_f32(), 1.5);

    let kmh: KilometersPerHour = Kilometers::new(120.0) / Hours::new(1.5);
    assert_eq!(kmh.as_f32(), 80.0);
    let mph: MilesPerHour = Miles::new(60.0) / Hours::new(1.0);
    assert_eq!(mph.as_f32(), 60.0);
    let mi: Miles = MilesPerHour::new(60.0) * Hours::new(0.5);
    assert_eq!(mi.as_f32(), 30.0);
}

#[test]
fn area_and_speed() {
    let a: SquareCentimeters = Centimeters::new(3.0) * Centimeters::new(4.0);
    assert_eq!(a.as_f32(), 12.0);
    let l: Centimeters = a / Centimeters::new(4.0);
    assert_eq!(l.as_f32(), 3.0);
    let a: SquareKilometers = Kilometers::new(2.0) * Kilometers::new(3.0);
    assert_eq!(a.as_f32(), 6.0);
    assert_eq!(SquareKilometers::new(1.0).as_square_meters().as_f32(), 1.0e6);

    let v: MetersPerSecond = Meters::new(100.0) / Seconds::new(10.0);
    assert_eq!(v.as_f32(), 10.0);
    let d: Meters = v * Seconds::new(10.0);
    assert_eq!(d.as_f32(), 100.0);
    let t: Seconds = Meters::new(100.0) / v;
    assert_eq!(t.as_f32(), 10.0);
}

#[test]
fn helpers() {
    let (lo, hi) = (Volts::new(2.5), Volts::new(4.2));
    assert_eq!(Volts::new(-3.0).abs(), Volts::new(3.0));
    assert_eq!(lo.min(hi), lo);
    assert_eq!(lo.max(hi), hi);
    assert_eq!(Volts::new(5.0).clamp(lo, hi), hi);
    assert!(lo < hi);
    assert_eq!(Volts::default(), Volts::ZERO);
    let cells = [Volts::new(3.6), Volts::new(3.7), Volts::new(3.8)];
    assert!(close(cells.into_iter().sum::<Volts>().as_f32(), 11.1));
}

#[test]
fn names_and_symbols() {
    assert_eq!(Kiloohms::SYMBOL, "kΩ");
    assert_eq!(Microamps::SYMBOL, "µA");
    assert_eq!(MilliampHours::SYMBOL, "mAh");
    assert_eq!(Decavolts::SYMBOL, "daV");
    assert_eq!(Celsius::SYMBOL, "°C");
}

#[test]
fn display() {
    assert_eq!(format!("{}", Millivolts::new(240.0)), "240 mV");
    assert_eq!(format!("{:.2}", Volts::new(1.23456)), "1.23 V");
    assert_eq!(format!("{}", Celsius::new(25.5)), "25.5 °C");
    assert_eq!(format!("{:?}", Kiloohms::new(4.5)), "Kiloohms(4.5)");
}

#[test]
fn as_into_and_from_agree() {
    let mv = Millivolts::new(240.0);
    let v = mv.as_volts();
    assert_eq!(v, Volts::new(0.24));
    assert_eq!(mv.into_volts(), v);
    let via_into: Volts = mv.into();
    assert_eq!(via_into, v);
    assert_eq!(Volts::from(mv), v);

    assert_eq!(mv.as_f32(), 240.0);
    assert_eq!(mv.into_f32(), 240.0);
    let raw: f32 = mv.into();
    assert_eq!(raw, 240.0);
    assert_eq!(f32::from(Celsius::new(25.0)), 25.0);

    // Make sure non-decimal units of the same quantity also convert?
    let k: Kelvin = Celsius::new(0.0).into();
    assert_eq!(k, Kelvin::new(273.15));
    let s: Seconds = Hours::new(1.0).into();
    assert_eq!(s, Seconds::new(3600.0));

    const UV: Microvolts = Millivolts::new(1.5).as_microvolts();
    assert_eq!(UV.as_f32(), 1500.0);
}

#[test]
fn quantity_traits_accept_any_unit() {
    fn in_volts(v: impl Voltage) -> Volts { v.into_volts() }

    assert_eq!(in_volts(Millivolts::new(250.0)), Volts::new(0.25));
    assert_eq!(in_volts(Kilovolts::new(0.5)), Volts::new(500.0));
    assert_eq!(in_volts(Volts::new(3.7)), Volts::new(3.7));

    fn borrowed<T: Temperature>(t: &T) -> Kelvin { t.as_kelvin() }
    assert_eq!(borrowed(&Celsius::new(0.0)), Kelvin::new(273.15));

    fn via_into<V: Voltage>(v: V) -> Microvolts { v.into() }
    assert_eq!(via_into(Millivolts::new(1.5)), Microvolts::new(1500.0));
    assert_eq!(via_into(Microvolts::new(7.0)), Microvolts::new(7.0));
}

#[test]
fn prefixed_celsius_keeps_the_offset() {
    let t = Millicelsius::new(25_000.0);
    assert_eq!(t.as_celsius(), Celsius::new(25.0));
    assert_eq!(t.as_kelvin(), Kelvin::new(298.15));
    assert!(close(t.as_fahrenheit().as_f32(), 77.0));
    assert_eq!(Celsius::new(-40.0).as_millicelsius(), Millicelsius::new(-40_000.0));
    assert!(close(Kelvin::new(373.15).as_millicelsius().as_f32(), 100_000.0));
    assert_eq!(Celsius::new(1.5).as_microcelsius(), Microcelsius::new(1.5e6));
    assert_eq!(Kilocelsius::new(1.0).as_millicelsius(), Millicelsius::new(1.0e6));
    let k: Kelvin = Decicelsius::new(250.0).into();
    assert_eq!(k, Kelvin::new(298.15));
    assert_eq!(Millicelsius::SYMBOL, "m°C");

    const T: Celsius = Millicelsius::new(1500.0).into_celsius();
    assert_eq!(T.as_f32(), 1.5);

    let avg = (Millicelsius::new(20_000.0) + Millicelsius::new(30_000.0)) / 2.0;
    assert_eq!(avg, Millicelsius::new(25_000.0));
}

#[test]
fn operations_without_a_unit_give_unknown_unit() {
    use crate::dim::{Area, Current, Scalar, Temperature, Voltage};
    use crate::scale::{CelsiusScale, Exp, ExpNeg, FeetScale, MilesScale};
    use crate::unknown::ops::{Sub, Mul, Div, Rem, Add};

    let x: UnknownUnit<Voltage, Exp<5>> = Kiloamps::new(2.0) * Hectoohms::new(3.0);
    assert_eq!(x.into_f32(), 6.0);
    let x: UnknownUnit<Mul<Voltage, Voltage>, Exp<0>> = Volts::new(2.0) * Volts::new(3.0);
    assert_eq!(x.into_f32(), 6.0);
    let x: UnknownUnit<Area, Mul<FeetScale, MilesScale>> = Feet::new(2.0) * Miles::new(3.0);
    assert_eq!(x.into_f32(), 6.0);
    let x: UnknownUnit<Div<Scalar, Voltage>, Exp<0>> = 1.0 / Volts::new(4.0);
    assert_eq!(x.into_f32(), 0.25);
    let x: UnknownUnit<Scalar, Exp<3>> = Kilovolts::new(1.0) / Volts::new(4.0);
    assert_eq!(x.into_f32(), 0.25);
    let x: UnknownUnit<Scalar, Div<CelsiusScale, CelsiusScale>> = Celsius::new(30.0) / Celsius::new(20.0);
    assert_eq!(x.into_f32(), 1.5);

    let x: UnknownUnit<Voltage, Add<ExpNeg<3>, ExpNeg<6>>> = Millivolts::new(240.0) + Microvolts::new(120.0);
    assert_eq!(x.into_f32(), 360.0);
    let x: UnknownUnit<Sub<Voltage, Current>, Exp<0>> = Volts::new(5.0) - Amps::new(2.0);
    assert_eq!(x.into_f32(), 3.0);
    let x: UnknownUnit<Temperature, Rem<CelsiusScale, Exp<0>>> = Celsius::new(30.0) % Kelvin::new(7.0);
    assert_eq!(x.into_f32(), 2.0);
    let x: UnknownUnit<Add<Voltage, Scalar>, Exp<0>> = Volts::new(1.0) + 0.5;
    assert_eq!(x.into_f32(), 1.5);
    let x: UnknownUnit<Sub<Scalar, Voltage>, Exp<0>> = 2.0 - Volts::new(0.5);
    assert_eq!(x.into_f32(), 1.5);

    const SUM: UnknownUnit<Voltage, Add<ExpNeg<3>, ExpNeg<6>>> = Millivolts::new(1.0).add(Microvolts::new(1.0));
    const RAW: f32 = SUM.into_f32();
    assert_eq!(RAW, 2.0);
}

#[test]
fn operations_with_a_unit_stay_typed() {
    let t: Celsius = 2.0 * Celsius::new(10.0);
    assert_eq!(t, Celsius::new(20.0));
    let t: Celsius = Celsius::new(10.0) * 2.0;
    assert_eq!(t, Celsius::new(20.0));
    let f: Feet = 3.0 * Feet::new(2.0);
    assert_eq!(f, Feet::new(6.0));
    let v: Millivolts = Millivolts::new(7.0) % Millivolts::new(4.0);
    assert_eq!(v, Millivolts::new(3.0));
    let v: Volts = Volts::new(1.0) - Volts::new(0.25);
    assert_eq!(v, Volts::new(0.75));
    let a: SquareFeet = Feet::new(10.0) * Feet::new(12.0);
    assert_eq!(a, SquareFeet::new(120.0));
    const MV: Millivolts = Millivolts::new(1.0).add(Millivolts::new(2.0));
    assert_eq!(MV, Millivolts::new(3.0));
}

/// Returns how many `f32` steps apart `a` and `b` are (if they are of the same sign).
fn steps_apart(a: f32, b: f32) -> u32 {
    if a == b {
        0
    } else if a.is_sign_negative() != b.is_sign_negative() {
        u32::MAX
    } else {
        a.to_bits().abs_diff(b.to_bits())
    }
}

#[test]
fn fahrenheit_to_celsius_stays_accurate_near_freezing() {
    for i in (-460 * 64)..=(1000 * 64) {
        let x = i as f32 / 64.0;
        let want = ((i - 2048) * 5) as f32 / 576.0;
        let got = Fahrenheit::new(x).as_celsius().as_f32();
        assert!(steps_apart(got, want) <= 2, "{x} °F: got {got:?}, want {want:?}");
    }
    assert_eq!(Fahrenheit::new(32.0).as_celsius(), Celsius::ZERO);
    assert_eq!(Fahrenheit::new(33.0).as_celsius(), Celsius::new(0.5555556));
    assert_eq!(Fahrenheit::new(32.5).as_millicelsius(), Millicelsius::new(277.77777));
}

#[test]
fn dimension_and_scale_are_usable_bounds() {
    use crate::unknown::ops;

    fn dimension<D: dim::Dimension>() {}
    fn scale<S: scale::Scale>() {}
    dimension::<dim::Voltage>();
    dimension::<dim::Scalar>();
    dimension::<ops::Mul<dim::Voltage, dim::Current>>();
    scale::<scale::Exp<3>>();
    scale::<scale::ExpNeg<3>>();
    scale::<scale::FeetScale>();
    scale::<ops::Add<scale::ExpNeg<3>, scale::ExpNeg<6>>>();

    fn acknowledge<D: dim::Dimension, S: scale::Scale>(u: UnknownUnit<D, S>) -> f32 { u.into_f32() }
    assert_eq!(acknowledge(Volts::new(2.0) * Volts::new(3.0)), 6.0);
    assert_eq!(acknowledge(Millivolts::new(1.0) + Microvolts::new(2.0)), 3.0);
}

#[test]
fn quotient_units_with_the_same_scale_are_different_types() {
    use crate::dim::Voltage;
    use crate::scale::Exp;
    use crate::unknown::ops;

    // The output type follows the exact units being divided, even though these all have the same scale.
    let a: OhmsPerMillimeter = Ohms::new(10.0) / Millimeters::new(4.0);
    let b: KiloohmsPerMeter = Kiloohms::new(10.0) / Meters::new(4.0);
    assert_eq!((a.as_f32(), b.as_f32()), (2.5, 2.5));
    assert_eq!((format!("{a}"), format!("{b}")), ("2.5 Ω/mm".into(), "2.5 kΩ/m".into()));
    assert_eq!((format!("{a:?}"), format!("{b:?}")), ("OhmsPerMillimeter(2.5)".into(), "KiloohmsPerMeter(2.5)".into()));
    let c: OhmsPerMicrometer = Ohms::new(10.0) / Micrometers::new(4.0);
    assert_eq!(c.as_f32(), 2.5);
    let d: OhmsPerKilometer = Ohms::new(10.0) / Kilometers::new(4.0);
    assert_eq!(d.as_f32(), 2.5);
    let e: MilliohmsPerMeter = Milliohms::new(10.0) / Meters::new(4.0);
    assert_eq!(e.as_f32(), 2.5);
    let f: OhmsPerFoot = Ohms::new(10.0) / Feet::new(4.0);
    assert_eq!(f.as_f32(), 2.5);

    // If there's no unit for the exact division, it uses the first unit with the right scale.
    let g: OhmsPerMeter = Milliohms::new(10.0) / Millimeters::new(4.0);
    assert_eq!(g.as_f32(), 2.5);

    // Converting between units with the same scale doesn't change the value.
    let x = OhmsPerMillimeter::new(0.1);
    assert_eq!(x.into_kiloohms_per_meter(), KiloohmsPerMeter::new(0.1));
    assert_eq!(OhmsPerMillimeter::from(x.into_kiloohms_per_meter()), x);
    assert_eq!(x.as_ohms_per_meter(), OhmsPerMeter::new(100.0));

    // Math that isn't a division shouldn't turn it into the other unit.
    let x: OhmsPerMillimeter = (a + a - a % a) * 2.0 / 4.0;
    assert_eq!(x, a);
    let x: OhmsPerMillimeter = 2.0 * a;
    assert_eq!(x.as_f32(), 5.0);
    let r: f32 = a / a;
    assert_eq!(r, 1.0);
    let r: f32 = a / b;
    assert_eq!(r, 1.0);

    // Going back to resistance and length.
    let r: Ohms = a * Millimeters::new(4.0);
    assert_eq!(r.as_f32(), 10.0);
    let r: Ohms = Millimeters::new(4.0) * a;
    assert_eq!(r.as_f32(), 10.0);
    let r: Kiloohms = a * Meters::new(4.0);
    assert_eq!(r.as_f32(), 10.0);
    let r: Kiloohms = Meters::new(4.0) * a;
    assert_eq!(r.as_f32(), 10.0);
    let l: Millimeters = Ohms::new(10.0) / a;
    assert_eq!(l.as_f32(), 4.0);
    let l: Meters = Kiloohms::new(10.0) / a;
    assert_eq!(l.as_f32(), 4.0);

    // Other quantities with that scale aren't affected.
    let x: UnknownUnit<ops::Div<Voltage, dim::Length>, Exp<3>> = Volts::new(10.0) / Millimeters::new(4.0);
    assert_eq!(x.into_f32(), 2.5);

    // Mixing the two in a sum still needs an explicit conversion.
    let x: UnknownUnit<dim::ResistancePerLength, ops::Add<scale::OhmsPerMillimeterScale, Exp<3>>> = a + b;
    assert_eq!(x.into_f32(), 5.0);
    let x: KiloohmsPerMeter = a.into_kiloohms_per_meter() + b;
    assert_eq!(x.as_f32(), 5.0);

    const R: OhmsPerMillimeter = Ohms::new(10.0).div(Millimeters::new(4.0));
    assert_eq!(R, a);
}

#[test]
fn product_units_with_the_same_scale_are_different_types() {
    use crate::dim::{Length, Resistivity, Voltage};
    use crate::scale::{Exp, ExpNeg, OhmMillimetersScale};
    use crate::unknown::ops;

    // Checks that the output type follows the specific units being multiplied (in either order), despite the fact that these all have the same scale.
    let a: OhmMillimeters = Ohms::new(10.0) * Millimeters::new(4.0);
    let b: MilliohmMeters = Milliohms::new(10.0) * Meters::new(4.0);
    assert_eq!((a.as_f32(), b.as_f32()), (40.0, 40.0));
    assert_eq!((format!("{a}"), format!("{b}")), ("40 Ω⋅mm".into(), "40 mΩ⋅m".into()));
    assert_eq!((format!("{a:?}"), format!("{b:?}")), ("OhmMillimeters(40.0)".into(), "MilliohmMeters(40.0)".into()));
    let x: OhmMillimeters = Millimeters::new(4.0) * Ohms::new(10.0);
    assert_eq!(x, a);
    let x: MilliohmMeters = Meters::new(4.0) * Milliohms::new(10.0);
    assert_eq!(x, b);
    let x: MicroohmCentimeters = Centimeters::new(4.0) * Microohms::new(10.0);
    assert_eq!(x.as_f32(), 40.0);

    // Asserts that if there's no unit for the exact product, it uses the first unit with the right scale.
    let x: MicroohmMeters = Milliohms::new(10.0) * Millimeters::new(4.0);
    assert_eq!(x.as_f32(), 40.0);

    // Asserts that converting between units with the same scale doesn't change the value.
    let x = OhmMillimeters::new(0.1);
    assert_eq!(x.into_milliohm_meters(), MilliohmMeters::new(0.1));
    assert_eq!(OhmMillimeters::from(x.into_milliohm_meters()), x);
    assert_eq!(OhmMillimeters::new(100.0).as_ohm_centimeters(), OhmCentimeters::new(10.0));

    // Asserts that math that isn't a product of two units does not turn it into the other unit.
    let x: OhmMillimeters = (a + a - a % a) * 2.0 / 4.0;
    assert_eq!(x, a);
    let x: OhmMillimeters = 2.0 * a;
    assert_eq!(x.as_f32(), 80.0);
    let r: f32 = a / b;
    assert_eq!(r, 1.0);

    // Tests going back to the units a unit is made of.
    let r: Ohms = a / Millimeters::new(4.0);
    assert_eq!(r.as_f32(), 10.0);
    let r: Milliohms = a / Meters::new(4.0);
    assert_eq!(r.as_f32(), 10.0);
    let l: Millimeters = a / Ohms::new(10.0);
    assert_eq!(l.as_f32(), 4.0);
    let l: Meters = a / Milliohms::new(10.0);
    assert_eq!(l.as_f32(), 4.0);
    let r: KiloohmsPerMeter = a / SquareMillimeters::new(4.0);
    assert_eq!(r.as_f32(), 10.0);

    // Tests that other quantities with that scale aren't affected.
    let x: UnknownUnit<ops::Mul<Voltage, Length>, ExpNeg<3>> = Volts::new(10.0) * Millimeters::new(4.0);
    assert_eq!(x.into_f32(), 40.0);
    let x: UnknownUnit<ops::Mul<Voltage, Voltage>, Exp<0>> = Volts::new(10.0) * Volts::new(4.0);
    assert_eq!(x.into_f32(), 40.0);

    // Asserts that mixing the two in a sum still needs an explicit conversion.
    let x: UnknownUnit<Resistivity, ops::Add<OhmMillimetersScale, ExpNeg<3>>> = a + b;
    assert_eq!(x.into_f32(), 80.0);
    let x: MilliohmMeters = a.into_milliohm_meters() + b;
    assert_eq!(x.as_f32(), 80.0);

    const X: OhmMillimeters = Ohms::new(10.0).mul(Millimeters::new(4.0));
    assert_eq!(X, a);
}

/// Checks that values can be reused in code that is only generic over `Unit` or a quantity trait.
#[test]
fn unit_and_quantity_traits_are_copy() {
    fn show_twice(u: impl Unit) -> (impl Unit, impl Unit) { (u, u) }
    fn convert_twice(r: impl Resistance) -> (Ohms, Milliohms) { (r.into_ohms(), r.into_milliohms()) }

    let (a, b) = show_twice(Volts::new(2.5));
    assert_eq!(format!("{a}"), format!("{b}"));

    let (a, b) = convert_twice(Kiloohms::new(2.0));
    assert!(close(a.as_f32(), 2e3));
    assert!(close(b.as_f32(), 2e6));
}

#[test]
fn f32_ext_types_raw_values() {
    let t: Celsius = 0.34_f32.celsius();
    assert_eq!(t, Celsius::new(0.34));
    let r: MilliohmsPerFoot = 2.5_f32.milliohms_per_foot();
    assert_eq!(r, MilliohmsPerFoot::new(2.5));
    let a: MetersPerSecondSquared = 9.8_f32.meters_per_second_squared();
    assert_eq!(a, MetersPerSecondSquared::new(9.8));
    
    let v: Millivolts = 19.25.microamps() * 4.5.kiloohms();
    assert_eq!(v, Millivolts::new(86.625));
}

#[test]
fn unknown_unit_turns_back_into_a_real_unit() {
    // Voltage divider.
    let (r1, tap, vref) = (Ohms::new(10_000.0), Volts::new(0.25), Volts::new(1.25));
    let r2: Ohms = (r1 * tap) / (vref - tap);
    assert_eq!(r2, Ohms::new(2_500.0));

    // It doesn't matter what order the operands are in.
    let r2: Ohms = (tap * r1) / (vref - tap);
    assert_eq!(r2, Ohms::new(2_500.0));
    let v: Volts = (r1 * tap) / r1;
    assert_eq!(v, tap);
    let r2: Ohms = r1 / (vref - tap) * tap;
    assert_eq!(r2, Ohms::new(2_500.0));

    // The result doesn't need to be one of the original quantities.
    let p: Watts = Volts::new(3.0) * Volts::new(3.0) / Ohms::new(2.0);
    assert_eq!(p, Watts::new(4.5));
    let p: Watts = Amps::new(3.0) * Amps::new(3.0) * Ohms::new(2.0);
    assert_eq!(p, Watts::new(18.0));
    let e: Joules = 0.5 * Farads::new(2.0) * (Volts::new(3.0) * Volts::new(3.0));
    assert_eq!(e, Joules::new(9.0));
    let d: Meters = 0.5 * MetersPerSecondSquared::new(10.0) * (Seconds::new(2.0) * Seconds::new(2.0));
    assert_eq!(d, Meters::new(20.0));

    // A ratio is still a plain `f32`.
    let ratio: f32 = (r1 * tap) / (tap * r1);
    assert_eq!(ratio, 1.0);

    const R2: Ohms = Ohms::new(10_000.0).mul(Volts::new(0.25)).div(Volts::new(1.0));
    assert_eq!(R2, Ohms::new(2_500.0));
}

#[test]
fn unknown_unit_works_on_the_right() {
    let g = 1.0 / Ohms::new(4.0);
    let i: Amps = Volts::new(8.0) * g;
    assert_eq!(i, Amps::new(2.0));
    let r: Ohms = 1.0 / g;
    assert_eq!(r, Ohms::new(4.0));
    let r: Ohms = 1.0 / (1.0 / Ohms::new(4.0) + 1.0 / Ohms::new(4.0));
    assert_eq!(r, Ohms::new(2.0));
    let i: Amps = Volts::new(8.0) / (Ohms::new(4.0) * Seconds::new(1.0)) * Seconds::new(1.0);
    assert_eq!(i, Amps::new(2.0));

    const I: Amps = Volts::new(8.0).mul(Volts::new(2.0).div(Volts::new(2.0).mul(Ohms::new(4.0))));
    assert_eq!(I, Amps::new(2.0));
}

#[test]
fn unknown_unit_keeps_track_of_scale() {
    use crate::dim::{Scalar, Voltage};
    use crate::scale::Exp;

    let r: Milliohms = (Kiloohms::new(2.0) * Millivolts::new(3.0)) / Kilovolts::new(4.0);
    assert_eq!(r.as_f32(), 1.5);
    let p: Microwatts = Millivolts::new(3.0) * Millivolts::new(3.0) / Ohms::new(2.0);
    assert_eq!(p.as_f32(), 4.5);

    // A valid dimension with a weird scale can be brought back to a normal scale.
    let x: UnknownUnit<Voltage, Exp<5>> = Kiloamps::new(2.0) * Hectoohms::new(3.0);
    let v: Volts = x * (Volts::new(1.0) / Hectovolts::new(1.0)) * (Volts::new(1.0) / Kilovolts::new(1.0));
    assert_eq!(v.as_f32(), 6.0);
    let x: UnknownUnit<Scalar, Exp<3>> = Kilovolts::new(6.0) / Volts::new(2.0);
    let i: Kiloamps = x * Amps::new(2.0);
    assert_eq!(i.as_f32(), 6.0);

    // Scales that aren't a power of ten work too, even if the intermediate one doesn't exist.
    let l: Feet = Feet::new(2.0) * Miles::new(3.0) / Miles::new(1.5);
    assert_eq!(l, Feet::new(4.0));
    let a: SquareFeet = Feet::new(2.0) * Feet::new(3.0) * Feet::new(4.0) / Feet::new(2.0);
    assert_eq!(a, SquareFeet::new(12.0));
    let v: MilesPerHour = MilesPerHour::new(60.0) / Hours::new(2.0) * Hours::new(1.0);
    assert_eq!(v, MilesPerHour::new(30.0));

    // Multiplying by something with a normal scale doesn't change which unit this is (there's two units with this scale).
    let r: OhmsPerMillimeter = OhmsPerMillimeter::new(2.0) * Volts::new(3.0) / Volts::new(3.0);
    assert_eq!(r, OhmsPerMillimeter::new(2.0));
}

#[test]
fn unknown_unit_can_be_added_to_the_same_dimension_and_scale() {
    use crate::dim::Voltage;
    use crate::scale::{Exp, ExpNeg};
    use crate::unknown::ops::{Add, Mul};

    // Parallel resistors.
    let (r1, r2) = (Ohms::new(6.0), Ohms::new(3.0));
    let r: Ohms = (r1 * r2) / (r1 + r2);
    assert_eq!(r, Ohms::new(2.0));

    // The operands are in a different order on each side here.
    let (v1, v2) = (Volts::new(9.0), Volts::new(3.0));
    let v: Volts = (v1 * r2 + r1 * v2) / (r1 + r2);
    assert_eq!(v, Volts::new(5.0));
    let v: Volts = (v1 * r2 - r1 * v2) / (r1 + r2);
    assert_eq!(v, Volts::new(1.0));
    let v: Volts = -(v1 * r2 % (r1 * v2)) / (r1 + r2);
    assert_eq!(v, Volts::new(-1.0));

    // This is just like adding two normal units with a different scale.
    let x: UnknownUnit<Mul<Voltage, Voltage>, Add<Exp<0>, ExpNeg<3>>> = Volts::new(1.0) * Volts::new(2.0) + Volts::new(3.0) * Millivolts::new(4.0);
    assert_eq!(x.into_f32(), 14.0);
}

#[test]
fn multiplying_unknown_unit_by_f32_does_not_change_its_type() {
    use crate::dim::Voltage;
    use crate::scale::Exp;
    use crate::unknown::ops::Mul;

    let x: UnknownUnit<Mul<Voltage, Voltage>, Exp<0>> = 2.0 * (Volts::new(2.0) * Volts::new(3.0)) * 4.0 / 2.0;
    assert_eq!(x.into_f32(), 24.0);
}

/// Checks that a meaningless value can't turn back into a real unit, no matter what you do to it.
#[test]
fn meaningless_values_stay_unknown() {
    use crate::dim::{Scalar, Voltage};
    use crate::scale::{CelsiusScale, Exp, ExpNeg};
    use crate::unknown::ops::{Add, Div, Mul};

    type Mixed = Add<ExpNeg<3>, ExpNeg<6>>;
    let x: UnknownUnit<Voltage, Mixed> = Millivolts::new(1.0) + Microvolts::new(1.0);
    let y: UnknownUnit<Voltage, Mixed> = x * 2.0;
    assert_eq!(y.into_f32(), 4.0);
    let y: UnknownUnit<Scalar, Div<Mixed, Mixed>> = x / x;
    assert_eq!(y.into_f32(), 1.0);
    let y: UnknownUnit<Voltage, Div<Mul<Mixed, ExpNeg<3>>, ExpNeg<3>>> = x * Milliohms::new(2.0) / Milliohms::new(2.0);
    assert_eq!(y.into_f32(), 2.0);
    let y: UnknownUnit<Voltage, Add<Mixed, Mixed>> = x + x;
    assert_eq!(y.into_f32(), 4.0);

    let x: UnknownUnit<Add<Voltage, Scalar>, Exp<0>> = Volts::new(1.0) + 1.0;
    let y: UnknownUnit<Div<Add<Voltage, Scalar>, Voltage>, Exp<0>> = x / Volts::new(2.0);
    assert_eq!(y.into_f32(), 1.0);

    // A ratio of two temperatures in °C can't be used to scale something else.
    let x: UnknownUnit<Scalar, Div<CelsiusScale, CelsiusScale>> = Celsius::new(30.0) / Celsius::new(20.0);
    let y: UnknownUnit<Voltage, Div<CelsiusScale, CelsiusScale>> = x * Volts::new(2.0);
    assert_eq!(y.into_f32(), 3.0);
    let y: UnknownUnit<Voltage, Div<CelsiusScale, CelsiusScale>> = Celsius::new(30.0) * Volts::new(2.0) / Celsius::new(20.0);
    assert_eq!(y.into_f32(), 3.0);

    // A weighted average is fine though.
    let (r1, r2) = (Ohms::new(1.0), Ohms::new(3.0));
    let t: Celsius = (Celsius::new(20.0) * r1 + Celsius::new(40.0) * r2) / (r1 + r2);
    assert_eq!(t, Celsius::new(35.0));
    let t: Millicelsius = Celsius::new(20.0) * Millivolts::new(3.0) / Volts::new(2.0);
    assert_eq!(t, Millicelsius::new(30.0));
}
