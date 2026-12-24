#![no_std]
//! Units of measure as zero-cost, `const`-friendly `f32` newtypes.
//!
//! Every unit is its own type: [`Volts`], [`Millivolts`], [`Celsius`],
//! [`Feet`], [`MilesPerHour`] and so on. Each one is an `f32` that is always in
//! that unit. The unit lives in the type instead of in the variable name.
//!
//! ```
//! use units::{Kiloohms, Microamps, Millivolts, Volts};
//!
//! const CELL_MAX: Volts = Volts::new(4.2);
//!
//! let v = Microamps::new(19.25) * Kiloohms::new(4.5); // V = I·R
//! let _: Millivolts = v; // µA × kΩ is mV, with no conversion
//! assert_eq!(v.as_f32(), 86.625);
//! assert!(v.as_volts() < CELL_MAX);
//! ```
//!
//! # The rule
//!
//! **Every operator does exactly the `f32` operation on the stored numbers.
//! The type system only picks the output type. If no type would make the raw
//! result correct, the result is an [`UnknownUnit`], which can't be used
//! until you acknowledge it with [`.into_f32()`](UnknownUnit::into_f32).**
//!
//! | Operation | Result |
//! |---|---|
//! | same unit `+ - %` | the same unit |
//! | different units `+ - %` (`mV + µV`) | [`UnknownUnit`]: convert one side first |
//! | unit `* /` unit | the unit that makes the raw product correct (µA × kΩ = mV), or [`UnknownUnit`] if none does |
//! | unit `* /` `f32`, `f32 *` unit | the same unit |
//! | unit `/` the same unit | `f32` (a ratio) |
//! | `.as_volts()`, `.into_volts()`, `.into()` | the only operations that convert |
//!
//! Adding two values in different units is the classic C bug
//! (`voltage_mv + voltage_uv`), so the result is an [`UnknownUnit`] you can't
//! use by accident. Adding two values in the *same* unit is always allowed,
//! even where physics would object: `Celsius + Celsius` is a plain `f32` add,
//! so averaging works.
//!
//! ```
//! use units::{Celsius, Kelvin};
//!
//! let temps = [Celsius::new(30.0), Celsius::new(20.0)];
//! let avg = temps.iter().sum::<Celsius>() / temps.len() as f32;
//! assert_eq!(avg, Celsius::new(25.0));
//! assert_eq!(avg.as_kelvin(), Kelvin::new(298.15));
//! ```
//!
//! # Conversions
//!
//! Each unit has a `const fn` for every other unit of its quantity: `as_*`
//! takes `&self` and `into_*` takes `self` (`Millivolts::as_volts`,
//! `Millivolts::into_microvolts`, ...). The same conversions are `From`/`Into`
//! impls, and `Into<f32>` gives the stored number. Each quantity also has a
//! trait ([`Voltage`], [`Current`], ...) implemented by all of its units, with
//! every conversion and `Into` every unit, so a function can accept any of
//! them:
//!
//! ```
//! use units::{Millivolts, Voltage, Volts};
//!
//! let mv = Millivolts::new(250.0);
//! assert_eq!(mv.as_volts(), Volts::new(0.25));
//! let v: Volts = mv.into();
//! assert_eq!(v, Volts::new(0.25));
//! let raw: f32 = mv.into();
//! assert_eq!(raw, 250.0);
//!
//! fn total(a: impl Voltage, b: impl Voltage) -> Volts {
//!     a.into_volts() + b.into_volts()
//! }
//! assert_eq!(total(Volts::new(1.5), mv), Volts::new(1.75));
//! ```
//!
//! # `const`
//!
//! Everything is usable in `const`. Operators are trait methods, which aren't
//! `const` on stable Rust, so each operator also exists as a `const fn`:
//! `.add()`, `.sub()`, `.mul()`, `.div()`, and so on. The `as_*` and `into_*`
//! conversions are `const fn`s too; the quantity traits' methods aren't.
//!
//! ```
//! use units::{Amps, Milliohms, Millivolts, Volts};
//!
//! const SHUNT: Milliohms = Milliohms::new(0.5);
//! const MAX_CURRENT: Amps = Amps::new(200.0);
//! const MAX_SHUNT_DROP: Millivolts = MAX_CURRENT.mul(SHUNT); // A × mΩ = mV
//! const MAX_SHUNT_DROP_V: Volts = MAX_SHUNT_DROP.into_volts();
//! assert_eq!(MAX_SHUNT_DROP_V.as_f32(), 0.1);
//! ```
//!
//! # Units that aren't a power of ten
//!
//! Units like [`Feet`], [`Hours`] and [`Celsius`] convert, add and compare
//! like any other. They multiply automatically when the exact product is
//! itself a declared unit: `Miles / Hours` is [`MilesPerHour`] and
//! `Milliamps * Hours` is [`MilliampHours`]. Otherwise the product is an
//! [`UnknownUnit`], so convert first: usually the cleanest pattern is to do the
//! math in SI units and convert once at the end.
//!
//! ```
//! use units::{Amps, Hours, Kilometers, KilometersPerHour, MilliampHours, Milliamps, Milliseconds};
//!
//! let speed = Kilometers::new(120.0) / Hours::new(1.5);
//! assert_eq!(speed, KilometersPerHour::new(80.0));
//!
//! let capacity: MilliampHours = Milliamps::new(2500.0) * Hours::new(2.0);
//! assert_eq!(capacity.as_f32(), 5000.0);
//!
//! // Coulomb counting: integrate in SI, convert once.
//! let charge = Amps::new(12.0) * Milliseconds::new(10.0); // Millicoulombs
//! let charge: MilliampHours = charge.into();
//! assert!((charge.as_f32() - 0.033_333).abs() < 1e-6);
//! ```
//!
//! # Results with no unit type
//!
//! Every operator compiles. When no unit fits, the result is an
//! [`UnknownUnit<D, S>`](UnknownUnit), where `D` and `S` name the quantity and
//! scale it would have (see [`unknown`] for the full list). Its only method is
//! [`into_f32`](UnknownUnit::into_f32): an explicit acknowledgement that hands
//! you the raw `f32` result, to use or rewrap as you see fit.
//!
//! ```
//! use units::unknown::Sum;
//! use units::{dim, scale, Hectoohms, Kiloamps, Microvolts, Millivolts, UnknownUnit};
//!
//! // 10⁵ V: the raw product is right, there's just no unit type for it.
//! let v = Kiloamps::new(2.0) * Hectoohms::new(3.0);
//! let _: UnknownUnit<dim::Voltage, scale::Exp<5>> = v;
//! assert_eq!(v.into_f32(), 6.0);
//!
//! // Different units: the raw sum is meaningless, but yours if you ask for it.
//! let sum = Millivolts::new(240.0) + Microvolts::new(120.0);
//! let _: UnknownUnit<dim::Voltage, Sum<scale::ExpNeg<3>, scale::ExpNeg<6>>> = sum;
//! assert_eq!(sum.into_f32(), 360.0);
//! ```
//!
//! # What doesn't compile
//!
//! Using an [`UnknownUnit`] as a unit:
//!
//! ```compile_fail,E0308
//! # use units::{Hectoohms, Kiloamps, Volts};
//! let _: Volts = Kiloamps::new(1.0) * Hectoohms::new(1.0);
//! ```
//!
//! Arithmetic on an [`UnknownUnit`] before acknowledging it:
//!
//! ```compile_fail,E0369
//! # use units::Volts;
//! let _ = (Volts::new(1.0) * Volts::new(1.0)) * 2.0;
//! ```
//!
//! ```compile_fail,E0277
//! # use units::{Hectoohms, Kiloamps, Volts};
//! let _ = Volts::new(1.0) * (Kiloamps::new(1.0) * Hectoohms::new(1.0));
//! ```
//!
//! Converting between quantities:
//!
//! ```compile_fail,E0277
//! # use units::{Amps, Volts};
//! let _: Amps = Volts::new(1.0).into();
//! ```
//!
//! Compound assignment with a different unit (`+=` can't change the type of
//! the left side):
//!
//! ```compile_fail,E0308
//! # use units::{Microvolts, Millivolts};
//! let mut v = Millivolts::new(1.0);
//! v += Microvolts::new(1.0);
//! ```
//!
//! Comparing different units:
//!
//! ```compile_fail,E0308
//! # use units::{Microvolts, Millivolts};
//! let _ = Millivolts::new(1.0) < Microvolts::new(1.0);
//! ```
//!
//! Adding a dimension or scale outside the crate (both traits are sealed;
//! quantities and scales are declared in `src/quantities.rs`):
//!
//! ```compile_fail,E0277
//! struct Luminosity;
//! impl units::dim::Dimension for Luminosity {}
//! ```
//!
//! # Adding units
//!
//! Every quantity, unit and relation is declared in `src/quantities.rs`. The
//! `units-macro` proc macro generates the types, their docs and the
//! multiplication tables from that list. See that file for the syntax.
//!
//! # Features
//!
//! - `defmt`: implements `defmt::Format` for every unit, printing like
//!   `Display` (`3.7 V`).
//!
//! # Tests
//!
//! The workspace builds for the microcontroller by default, so run the tests
//! on the host:
//!
//! ```text
//! cargo test -p units --target x86_64-unknown-linux-gnu
//! ```

#[doc(hidden)]
pub mod internal;

mod quantities;
pub use quantities::*;

pub mod unknown;
pub use unknown::UnknownUnit;

#[cfg(test)]
mod tests;

/// Trait representing a unit.
/// 
/// u_TODO add the rest of the traits that all the unit types implement to here
pub trait Unit: core::fmt::Display {}