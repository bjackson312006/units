//! Internal type system machinery.

use crate::{unknown::{ops::{Sub, Mul, Div, Rem, Add}, UnknownUnit}, unknown};

pub(crate) mod sealed {
    /// Sealer for [`Dimension`](super::Dimension) and [`Scale`](super::Scale).
    pub trait Sealed {}
}

/// Marker trait for types that represent a dimension (a quantity).
pub trait Dimension: sealed::Sealed {}
/// Marker trait for types that represent a scale.
pub trait Scale: sealed::Sealed {}

// NOTE: `Exp<>` and `ExpNeg` are different types because rust-analyzer can't resolve negative const generics when you are cross-compiling for
// targets with a different pointer size, which makes it show types as unknown in VSCode. Weird!

/// Represents a scale of `10^E`. For example, `Exp<3>` is kilo.
pub struct Exp<const E: u8>;
impl<const E: u8> sealed::Sealed for Exp<E> {}
impl<const E: u8> Scale for Exp<E> {}

/// Represents a scale of `10^-E`. For example, `ExpNeg<3>` is milli.
pub struct ExpNeg<const E: u8>;
impl<const E: u8> sealed::Sealed for ExpNeg<E> {}
impl<const E: u8> Scale for ExpNeg<E> {}

/// Marker trait for types that are `#[repr(transparent)]` over `f32`.
///
/// # Safety
/// `Self` must be `#[repr(transparent)]` over `f32`.
pub unsafe trait Raw: Copy {}

/// Trait for types that are a unit (i.e., something with a dimension and a scale).
///
/// (The public equivalent of this is the `Unit` trait (sealed) marker trait).
#[diagnostic::on_unimplemented(
    message = "`{Self}` is not a unit type",
    label = "not a unit",
    note = "Only unit types or raw `f32`s can be used here. If you have an `UnknownUnit`, you need to acknowledge it with `into_f32()` to use it again."
)]
pub trait UnitInternal: Raw {
    type Dim: Dimension;
    type Scale: Scale;
    const SYMBOL: &'static str;
}

// "LOOKUP TABLE" TRAITS

/// Gets the type `T` of the quantity `Self` at a particular `Scale`. Ex. if `Self` is `Voltage` and `Scale` is `Exp<3>`, `T` will be `Kilovolts`.
pub trait Named<S: Scale>: Dimension { type T: Raw; }
/// Gets the output scale of `Self * Rhs`.
pub trait MulScale<Rhs: Scale>: Scale { type Output: Scale; }
/// Gets the output scale of `Self / Rhs`.
pub trait DivScale<Rhs: Scale>: Scale { type Output: Scale; }
/// Gets the output dimension of `Self * Rhs`.
pub trait MulDimension<Rhs: Dimension>: Dimension { type Output: Dimension; }
/// Gets the output dimension of `Self / Rhs`.
pub trait DivDimension<Rhs: Dimension>: Dimension { type Output: Dimension; }
/// Gets the output scale of `Self * Rhs`, where `Self` and `Rhs` are dimensions, and `A` and `B` are their respective scales.
///
/// This will usually just forward to [`MulScale`]. The dimensions are only relevant for units that are defined as a product. For example, `Ohms * Millimeters`
/// and `Milliohms * Meters` have the same scale, but they need to output different types (`OhmMillimeters` and `MilliohmMeters`).
pub trait MulScaleOf<Rhs: Dimension, A: Scale, B: Scale>: Dimension { type Output: Scale; }
/// Gets the output scale of `Self / Rhs`, where `Self` and `Rhs` are dimensions, and `A` and `B` are their respective scales.
///
/// Usually, this just forwards to [`DivScale`]. The dimensions only matter for units that are defined as a quotient. For example, `Ohms / Millimeters`
/// and `Kiloohms / Meters` have the same scale, but they need to output different types (`OhmsPerMillimeter` and `KiloohmsPerMeter`).
pub trait DivScaleOf<Rhs: Dimension, A: Scale, B: Scale>: Dimension { type Output: Scale; }
/// Trait for operators that combine stuff (aka. `+`, `-`, and `%`).
pub trait CombineOp {
    type DimOf<A: Dimension, B: Dimension>: Dimension;
    type ScaleOf<A: Scale, B: Scale>: Scale;
}

/// Represents `+` operation.
pub struct OpAdd;
impl CombineOp for OpAdd {
    type DimOf<A: Dimension, B: Dimension> = Add<A, B>;
    type ScaleOf<A: Scale, B: Scale> = Add<A, B>;
}

/// Represents `-` operation.
pub struct OpSub;
impl CombineOp for OpSub {
    type DimOf<A: Dimension, B: Dimension> = Sub<A, B>;
    type ScaleOf<A: Scale, B: Scale> = Sub<A, B>;
}

/// Represents `%` operation.
pub struct OpRem;
impl CombineOp for OpRem {
    type DimOf<A: Dimension, B: Dimension> = Rem<A, B>;
    type ScaleOf<A: Scale, B: Scale> = Rem<A, B>;
}

/// Gets the dimension of `Self Op Rhs`. If `Self` and `Rhs` have the same dimension, then `Output` will be that dim. Otherwise, it will be `Op::DimOf<Self, Rhs>`.
pub trait CombineDim<Rhs: Dimension, Op: CombineOp>: Dimension { type Output: Dimension; }
/// Gets the scale of `Self Op Rhs`. If `Self` and `Rhs` have the same scale, then `Output` will be that scale. Otherwise, it will be `Op::ScaleOf<Self, Rhs>`.
pub trait CombineScale<Rhs: Scale, Op: CombineOp>: Scale { type Output: Scale; }

/// Gets the full output type (quantity + scale + unittype) of `Self * Rhs`.
pub trait MulBy<Rhs: UnitInternal>: UnitInternal { type Output: Raw; }
impl<Lhs: UnitInternal, Rhs: UnitInternal> MulBy<Rhs> for Lhs
where
    Lhs::Dim: MulDimension<Rhs::Dim>,
    Lhs::Dim: MulScaleOf<Rhs::Dim, Lhs::Scale, Rhs::Scale>,
    <Lhs::Dim as MulDimension<Rhs::Dim>>::Output: Named<<Lhs::Dim as MulScaleOf<Rhs::Dim, Lhs::Scale, Rhs::Scale>>::Output>,
{
    type Output = <<Lhs::Dim as MulDimension<Rhs::Dim>>::Output as Named<<Lhs::Dim as MulScaleOf<Rhs::Dim, Lhs::Scale, Rhs::Scale>>::Output>>::T;
}

/// Gets the full output type (quantity + scale + unittype) of `Self / Rhs`.
pub trait DivBy<Rhs: UnitInternal>: UnitInternal { type Output: Raw; }
impl<Lhs: UnitInternal, Rhs: UnitInternal> DivBy<Rhs> for Lhs
where
    Lhs::Dim: DivDimension<Rhs::Dim>,
    Lhs::Dim: DivScaleOf<Rhs::Dim, Lhs::Scale, Rhs::Scale>,
    <Lhs::Dim as DivDimension<Rhs::Dim>>::Output: Named<<Lhs::Dim as DivScaleOf<Rhs::Dim, Lhs::Scale, Rhs::Scale>>::Output>,
{
    type Output = <<Lhs::Dim as DivDimension<Rhs::Dim>>::Output as Named<<Lhs::Dim as DivScaleOf<Rhs::Dim, Lhs::Scale, Rhs::Scale>>::Output>>::T;
}

/// Gets the output type (dim + scale) of `Self Op Rhs`. This basically just forwards CombineDim and CombineScale.
pub trait CombineBy<Rhs: UnitInternal, Op: CombineOp>: UnitInternal { type Output: Raw; }

impl<Lhs: UnitInternal, Rhs: UnitInternal, Op: CombineOp> CombineBy<Rhs, Op> for Lhs
where
    Lhs::Dim: CombineDim<Rhs::Dim, Op>,
    Lhs::Scale: CombineScale<Rhs::Scale, Op>,
    <Lhs::Dim as CombineDim<Rhs::Dim, Op>>::Output: Named<<Lhs::Scale as CombineScale<Rhs::Scale, Op>>::Output>,
{
    type Output = <<Lhs::Dim as CombineDim<Rhs::Dim, Op>>::Output as Named<<Lhs::Scale as CombineScale<Rhs::Scale, Op>>::Output>>::T;
}
impl<D: Dimension, Op: CombineOp> CombineDim<D, Op> for D { type Output = D; }
impl<S: Scale, Op: CombineOp> CombineScale<S, Op> for S { type Output = S; }

// ---------------------------------------------------------------------------------------------------------------------------
// SET UP `f32` AS THE SCALAR TYPE

/// Represents a dimensionless/unitless value.
pub struct Scalar;
impl sealed::Sealed for Scalar {}
impl Dimension for Scalar {}

// SAFETY: `f32` is an `f32`.
unsafe impl Raw for f32 {}
impl UnitInternal for f32 {
    type Dim = Scalar;
    type Scale = Exp<0>;
    const SYMBOL: &'static str = "";
}
impl Named<Exp<0>> for Scalar { type T = f32; }
impl<D: Dimension> MulDimension<Scalar> for D { type Output = D; }
impl<D: Dimension> DivDimension<Scalar> for D { type Output = D; }
impl<D: Dimension, A: MulScale<B>, B: Scale> MulScaleOf<Scalar, A, B> for D { type Output = A::Output; }
impl<D: Dimension, A: DivScale<B>, B: Scale> DivScaleOf<Scalar, A, B> for D { type Output = A::Output; }

// ---------------------------------------------------------------------------------------------------------------------------

// Implement the marker traits for the UnknownUnit ops.
macro_rules! op_markers {
    ($($op:ident),*) => {$(
        impl<A, B> sealed::Sealed for $op<A, B> {}
        impl<A: Dimension, B: Dimension> Dimension for $op<A, B> {}
        impl<A: Scale, B: Scale> Scale for $op<A, B> {}
    )*};
}
op_markers!(Mul, Div, Add, Sub, Rem);

// Set up Named for the UnknownUnit ops. These ops will always be UnknownUnit because there is no real unit type no matter the scale.
impl<A: Dimension, B: Dimension, S: Scale> Named<S> for unknown::ops::Mul<A, B> { type T = UnknownUnit<Self, S>; }
impl<A: Dimension, B: Dimension, S: Scale> Named<S> for unknown::ops::Div<A, B> { type T = UnknownUnit<Self, S>; }
impl<A: Dimension, B: Dimension, S: Scale> Named<S> for unknown::ops::Add<A, B> { type T = UnknownUnit<Self, S>; }
impl<A: Dimension, B: Dimension, S: Scale> Named<S> for unknown::ops::Sub<A, B> { type T = UnknownUnit<Self, S>; }
impl<A: Dimension, B: Dimension, S: Scale> Named<S> for unknown::ops::Rem<A, B> { type T = UnknownUnit<Self, S>; }

// ---------------------------------------------------------------------------------------------------------------------------
// CONST OPS

union Cast<T: Copy> {
    unit: T,
    raw: f32,
}

/// Unwraps a unit into the raw `f32`. This is zero-cost.
#[inline]
pub const fn raw<T: Raw>(unit: T) -> f32 {
    const { assert!(size_of::<T>() == size_of::<f32>()) };
    // SAFETY: `Raw` guarantees `T` is `#[repr(transparent)]` over `f32`.
    unsafe { Cast { unit }.raw }
}

/// Wraps an `f32` into `T`. This is zero-cost.
#[inline]
pub const fn from_raw<T: Raw>(raw: f32) -> T {
    const { assert!(size_of::<T>() == size_of::<f32>()) };
    // SAFETY: `Raw` guarantees `T` is `#[repr(transparent)]` over `f32`.
    unsafe { Cast::<T> { raw }.unit }
}

// OPERATION FUNCTIONS! These are literally just raw ops on the `f32`s. The output types are solved by the type system at compile-time.
#[inline]
pub const fn mul<Lhs: MulBy<Rhs>, Rhs: UnitInternal>(lhs: Lhs, rhs: Rhs) -> Lhs::Output { from_raw(raw(lhs) * raw(rhs)) }
#[inline]
pub const fn div<Lhs: DivBy<Rhs>, Rhs: UnitInternal>(lhs: Lhs, rhs: Rhs) -> Lhs::Output { from_raw(raw(lhs) / raw(rhs)) }
#[inline]
pub const fn add<Lhs: CombineBy<Rhs, OpAdd>, Rhs: UnitInternal>(lhs: Lhs, rhs: Rhs) -> Lhs::Output { from_raw(raw(lhs) + raw(rhs)) }
#[inline]
pub const fn sub<Lhs: CombineBy<Rhs, OpSub>, Rhs: UnitInternal>(lhs: Lhs, rhs: Rhs) -> Lhs::Output { from_raw(raw(lhs) - raw(rhs)) }
#[inline]
pub const fn rem<Lhs: CombineBy<Rhs, OpRem>, Rhs: UnitInternal>(lhs: Lhs, rhs: Rhs) -> Lhs::Output { from_raw(raw(lhs) % raw(rhs)) }