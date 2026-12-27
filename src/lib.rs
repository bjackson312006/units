#![no_std]
//! This crate provides a bunch of `f32`-backed types for units. All the types provide built-in conversion methods to other types in this crate. This crate also includes a type solver
//! that automatically determines the ou
//! 
//! This crate was designed with three main goals in mind:
//! ### Simplicity and Explicitness
//! Every type provided by this crate is a simple `f32` wrapper. There are never any implicit conversions or normalizations to base units when you create an object. For example, consider the code below:
//! ```rust,ignore
//! let i: Milliamps = 110.43.milliamps();
//! let i: Milliamps = Milliamps::new(110.43);
//! ```
//! This code demonstrates the two ways you can create a `Milliamps` value using this crate. As far as the generated code is concerned, these two operations are identical to:
//! ```rust,ignore
//! let i: f32 = 110.43_f32;
//! let i: f32 = 110.43_f32;
//! ```
//! In other words, the types are just sugar for the type system. They are fully zero-cost to use and can be re-interpreted as their `f32`s at zero-cost as well.
//! 
//! As such, unit conversions are always explicit and produce a new type:
//! ```rust,ignore
//! let i: Milliamps = Milliamps::new(110.43);
//! let i: Amps = i.into_amps(); // calling `i.into_amps()` automatically produces the `Amps` type.
//! ```
//! `Amps`, again, is just an `f32` under the hood. The [`Milliamps::into_amps`] method simply just does:
//! ```rust,ignore
//! pub const fn into_amps(self) -> Amps {
//!    Amps(self.0 / 1000.0)
//! }
//! ```
//! There is nothing fancier going on than that.
//! 
//! In fact, because this crate uses codegen rather than a proc macro, you can ctrl+click in your IDE on any conversion method you see to peek at the exact operation being computed if you're curious.
//! 
//! ### Const-compatibility
//! All the types in this crate can be used to their full extent in a `const` context. All the constructors and conversion methods are const.
//! All the arithmetic methods are const-compatible as well. This allows you to use the types in operations inside const blocks (you just need to call the methods explicitly instead of using the
//! overloaded operators since const traits aren't stabilized as of writing this).
//! 
//! ### Easy Math
//! This crate includes a type solver that automatically determines the correct output type of unit operations. Here are some examples:
//! ```rust,ignore
//! let i = Microamps::new(12.0);
//! let r = Kiloohms::new(13.0);
//! let v: Millivolts = i * r;
//! ```
//! This example shows the type solver determining `Millivolts` as the correct output type for a multiplication operation between `Microamps` and `Kiloohms`.
//!
//! ```rust,ignore
//! let ft: Feet = Feet::new(12.0) * 1.10;
//! ```
//! You can also scale values by normal `f32` scalers if you want.
//! 
//! 
//! And, if you try computing an invalid operation, you will get out an [UnknownUnit].
//! ```rust,ignore
//! let v1 = Millivolts::new(10.0);
//! let v2 = Volts::new(12.0);
//! let v3: UnknownUnit<Voltage, Add<ExpNeg<3>, Exp<0>>> = v1 + v2;
//! ```
//! [UnknownUnit] gives you the dimension and scale of the value (in this case, the dimension is `Voltage` and the scale is `Add<ExpNeg<3>, Exp<0>>`).
//! 
//! The point of [UnknownUnit] is to give you a heads-up that whatever you've computed is invalid as far as the type system is concerned. However, if you want to use the value anyway,
//! you can type-erase it into its raw `f32` using the zero-cost [UnknownUnit::into_f32] method.
//! 
//! Of course, in the example above, using [UnknownUnit::into_f32] would be a bad idea because `Millivolts + Volts` does not result in a meaningful value. So, the correct thing to do would be to
//! convert one of the operands to the other operand's unit:
//! ```rust,ignore
//! let v1 = Millivolts::new(10.0);
//! let v2 = Volts::new(12.0);
//! let v3: Volts = v1.into_volts() + v2;
//! ```
//! Now, the result is valid, so you get out `Volts`.
//! 
//! 
//! All of this stuff happens with zero runtime cost. It is purely fancy type-system solving. Again, all of these types are just `f32`s. So, when you add together two types in this crate, it is identical
//! to adding together two raw `f32`s.
//! 
//! # Examples
//! The following code shows some examples for how this crate works and can be used. The example code can be found and ran in `examples/example.rs`.
//! ```rust,ignore
//! use units::*;
//!
//! fn main() {
//!   // Test different relations.
//!    let v: Millivolts = Microamps::new(12.0) * Kiloohms::new(13.0);
//!    let p: Microwatts = Volts::new(10.2) * Microamps::new(12.49);
//!    let i: Milliamps = Millivolts::new(12.0) / Ohms::new(0.0);
//!    println!("{v}, {p}, {i}");
//!
//!    // You can do this using the `F32Ext` typer methods instead of `::new()` if you prefer.
//!    let v: Millivolts = 12.0.microamps() * 13.0.kiloohms();
//!    let p: Microwatts = 10.2.volts() * 12.49.microamps();
//!    let i: Milliamps = 12.0.millivolts() / 0.0.ohms();
//!    println!("{v}, {p}, {i}");
//!
//!    // You can add units.
//!    let t1: Celsius = Celsius::new(12.1) + Celsius::new(0.5);
//!    let t2: Celsius = Celsius::new(4.5) - Celsius::new(10.0);
//!    println!("{t1}, {t2}");
//!
//!    // You can multiply units by scalars.
//!    let v1: Volts = Volts::new(12.11) * 0.25;
//!    println!("{v1}");
//!
//!    // You can calculate ratios/percentages.
//!    let ratio: f32 = Feet::new(10.0) / Feet::new(25.0);
//!    println!("{ratio}");
//!
//!    // Most implrtantly, you can do lots of unit conversions.
//!    let s1: MetersPerSecond = Meters::new(10.0) / Seconds::new(15.0);
//!    let s2: MilesPerHour = s1.into_miles_per_hour();
//!    let s3: KilometersPerHour = s1.into_kilometers_per_hour();
//!    println!("{s1}, {s2}, {s3}");
//!
//!    // You can do all of this stuff in const.
//!    const UNIT_RES: OhmsPerMillimeter = const {
//!        const fn copper_thickness(weight: OuncesPerSquareFoot) -> Micrometers { Micrometers::new(34.8).mul(weight.div(OuncesPerSquareFoot::new(1.0))) }
//!        const fn copper_resistivity(temp: Celsius) -> OhmMeters { 
//!            const T_20: Celsius = Celsius::new(20.0);
//!            const P_20: OhmMeters = OhmMeters::new(1.724e-8);
//!            const ALPHA: f32 = 0.00393;
//!            P_20.mul(1.0 + ALPHA * temp.sub(T_20).into_f32())
//!        }
//!
//!        const TRACE_WIDTH: Millimeters = Millimeters::new(0.71);
//!        const COPPER_AREADENSITY: OuncesPerSquareFoot = OuncesPerSquareFoot::new(0.5);
//!        const AREA: SquareMicrometers = copper_thickness(COPPER_AREADENSITY).mul(TRACE_WIDTH.into_micrometers());
//!        let topm = copper_resistivity(Celsius::new(20.0)).div(AREA);
//!        topm.into_ohms_per_millimeter()
//!    };
//!    println!("{UNIT_RES}");
//! }
//! ```

#[doc(hidden)]
pub mod internal;
#[doc(hidden)]
pub mod exponents;

#[rustfmt::skip] // Generated by `units-codegen`.
mod quantities;
pub use quantities::*;

pub mod unknown;
pub use unknown::UnknownUnit;

#[cfg(test)]
mod tests;

core::cfg_select! {
    feature = "defmt" => {
        /// Trait representing a unit.
        pub trait Unit: Copy + core::fmt::Display + defmt::Format {}
        // u_TODO add the rest of the traits that all the unit types implement to here
    },

    _ => {
        /// Trait representing a unit.
        pub trait Unit: Copy + core::fmt::Display {}
        // u_TODO add the rest of the traits that all the unit types implement to here
    }
}