#![no_std]
//! u_TODO crate docs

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