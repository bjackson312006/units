//! Internal type system machinery.
//!
//! This stuff is `pub` because the bounds on public items have to name
//! these types. However, nothing in this module is meant to be used directly.
//! That is why it is hidden from public docs.

use crate::unknown::{ops::{Sub, Mul, Div, Rem, Add}, UnknownUnit};

/// Marker trait for types that represent a scale.
pub trait Scale {}

// NOTE: `Exp<>` and `ExpNeg` are different types because rust-analyzer can't resolve negative const generics when you are cross-compiling for
// targets with a different pointer size, which makes it show types as unknown in VSCode. Weird!

/// Represents a scale of `10^E`. For example, `Exp<3>` is kilo.
pub struct Exp<const E: u8>;
impl<const E: u8> Scale for Exp<E> {}

/// Represents a scale of `10^-E`. For example, `ExpNeg<3>` is milli.
pub struct ExpNeg<const E: u8>;
impl<const E: u8> Scale for ExpNeg<E> {}

/// Marker trait for types that are `#[repr(transparent)]` over `f32`.
///
/// # Safety
/// `Self` must be `#[repr(transparent)]` over `f32`.
pub unsafe trait Raw: Copy {}

/// Trait for types that are a unit (i.e., something with a dimension and a scale).
///
/// See [`Unit`] for the public (sealed) marker trait.
#[diagnostic::on_unimplemented(
    message = "`{Self}` is not a unit type",
    label = "not a unit",
    note = "Only unit types or raw `f32`s can be used here. If you have an `UnknownUnit`, you need to acknowledge it with `into_f32()` to use it again."
)]
pub trait UnitInternal: Raw {
    type Dim;
    type Scale: Scale;
    const SYMBOL: &'static str;
}

// "LOOKUP TABLE" TRAITS

/// Gets the type `T` of the quantity `Self` at a particular `Scale`. Ex. if `Self` is `Voltage` and `Scale` is `Exp<3>`, `T` will be `Kilovolts`.
pub trait Named<Scale> { type T: Raw; }
/// Gets the output scale of `Self * Rhs`.
pub trait MulScale<Rhs> { type Output; }
/// Gets the output scale of `Self / Rhs`.
pub trait DivScale<Rhs> { type Output; }
/// Gets the output dimension of `Self * Rhs`.
pub trait MulDimension<Rhs> { type Output; }
/// Gets the output dimension of `Self / Rhs`.
pub trait DivDimension<Rhs> { type Output; }

/// One of `+`, `-` and `%`, and the marker it leaves in an [`UnknownUnit`]
/// when its operands differ: [`Sum`], [`Difference`] or [`Remainder`].
///
/// The marker is a generic associated type, so the three operators share one
/// [`CombineDim`]/[`CombineScale`] table instead of emitting three. With a
/// concrete operator the projection resolves, so `UnknownUnit<Sum<…>, …>` is
/// what rustc and rust-analyzer display.
pub trait CombineOp {
    type Of<A, B>;
}

/// `+`.
pub struct OpAdd;
/// `-`.
pub struct OpSub;
/// `%`.
pub struct OpRem;

impl CombineOp for OpAdd {
    type Of<A, B> = Add<A, B>;
}

impl CombineOp for OpSub {
    type Of<A, B> = Sub<A, B>;
}

impl CombineOp for OpRem {
    type Of<A, B> = Rem<A, B>;
}

/// The quantity of `Self op R` for `op` one of `+ - %`: `Self` if both are
/// the same, otherwise `Op::Of<Self, R>`.
pub trait CombineDim<Rhs, Op> { type Output; }

/// The scale of `Self op R` for `op` one of `+ - %`: `Self` if both are the
/// same, otherwise `Op::Of<Self, R>`.
pub trait CombineScale<Rhs, Op> { type Output; }

/// `L × R`: the three lookups (quantity, scale, unit type) in one bound.
pub trait MulBy<R: UnitInternal>: UnitInternal { type Output: Raw; }

impl<Lhs: UnitInternal, Rhs: UnitInternal> MulBy<Rhs> for Lhs
where
    Lhs::Dim: MulDimension<Rhs::Dim>,
    Lhs::Scale: MulScale<Rhs::Scale>,
    <Lhs::Dim as MulDimension<Rhs::Dim>>::Output: Named<<Lhs::Scale as MulScale<Rhs::Scale>>::Output>,
{
    type Output =
        <<Lhs::Dim as MulDimension<Rhs::Dim>>::Output as Named<<Lhs::Scale as MulScale<Rhs::Scale>>::Output>>::T;
}

/// `L / R`: the three lookups (quantity, scale, unit type) in one bound.
pub trait DivBy<Rhs: UnitInternal>: UnitInternal {
    type Output: Raw;
}

impl<Lhs: UnitInternal, Rhs: UnitInternal> DivBy<Rhs> for Lhs
where
    Lhs::Dim: DivDimension<Rhs::Dim>,
    Lhs::Scale: DivScale<Rhs::Scale>,
    <Lhs::Dim as DivDimension<Rhs::Dim>>::Output: Named<<Lhs::Scale as DivScale<Rhs::Scale>>::Output>,
{
    type Output = <<Lhs::Dim as DivDimension<Rhs::Dim>>::Output as Named<<Lhs::Scale as DivScale<Rhs::Scale>>::Output>>::T;
}

/// `L op R` for `op` one of `+ - %` (chosen by `Op`): the same unit if both
/// operands are, otherwise an [`UnknownUnit`] with a [`Sum`], [`Difference`]
/// or [`Remainder`] quantity or scale.
pub trait CombineBy<Rhs: UnitInternal, Op>: UnitInternal {
    type Output: Raw;
}

impl<Lhs: UnitInternal, Rhs: UnitInternal, Op> CombineBy<Rhs, Op> for Lhs
where
    Lhs::Dim: CombineDim<Rhs::Dim, Op>,
    Lhs::Scale: CombineScale<Rhs::Scale, Op>,
    <Lhs::Dim as CombineDim<Rhs::Dim, Op>>::Output: Named<<Lhs::Scale as CombineScale<Rhs::Scale, Op>>::Output>,
{
    type Output = <<Lhs::Dim as CombineDim<Rhs::Dim, Op>>::Output as Named<<Lhs::Scale as CombineScale<Rhs::Scale, Op>>::Output>>::T;
}

impl<D, Op> CombineDim<D, Op> for D { type Output = D; }

impl<S, Op> CombineScale<S, Op> for S { type Output = S; }

// ---------------------------------------------------------------------------
// Plain `f32` is the dimensionless unit, so scaling by a number goes through
// the same operator impls as everything else.

/// The dimension of a plain `f32`.
pub struct Scalar;

// SAFETY: `f32` is trivially an `f32`.
unsafe impl Raw for f32 {}

impl UnitInternal for f32 {
    type Dim = Scalar;
    type Scale = Exp<0>;
    const SYMBOL: &'static str = "";
}

impl Named<Exp<0>> for Scalar {
    type T = f32;
}

impl<D> MulDimension<Scalar> for D {
    type Output = D;
}

impl<D> DivDimension<Scalar> for D {
    type Output = D;
}

// ---------------------------------------------------------------------------
// Unknown quantities have no unit type at any scale. (Unknown scales of known
// quantities are emitted per quantity by the macro, so the impls don't
// overlap.)

impl<A, B, S> Named<S> for Mul<A, B> {
    type T = UnknownUnit<Self, S>;
}

impl<A, B, S> Named<S> for Div<A, B> {
    type T = UnknownUnit<Self, S>;
}

impl<A, B, S> Named<S> for Add<A, B> {
    type T = UnknownUnit<Self, S>;
}

impl<A, B, S> Named<S> for Sub<A, B> {
    type T = UnknownUnit<Self, S>;
}

impl<A, B, S> Named<S> for Rem<A, B> {
    type T = UnknownUnit<Self, S>;
}

// ---------------------------------------------------------------------------
// Const-compatible operations.

union Cast<T: Copy> {
    unit: T,
    raw: f32,
}

/// The stored `f32` of any unit.
#[inline]
pub const fn raw<T: Raw>(unit: T) -> f32 {
    const { assert!(size_of::<T>() == size_of::<f32>()) };
    // SAFETY: `Raw` guarantees `T` is `#[repr(transparent)]` over `f32`.
    unsafe { Cast { unit }.raw }
}

/// Wraps an `f32` as any unit, without converting.
#[inline]
pub const fn from_raw<T: Raw>(raw: f32) -> T {
    const { assert!(size_of::<T>() == size_of::<f32>()) };
    // SAFETY: `Raw` guarantees `T` is `#[repr(transparent)]` over `f32`.
    unsafe { Cast::<T> { raw }.unit }
}

/// Multiplies the stored numbers; only the type is computed.
#[inline]
pub const fn mul<L: MulBy<R>, R: UnitInternal>(lhs: L, rhs: R) -> L::Output {
    from_raw(raw(lhs) * raw(rhs))
}

/// Divides the stored numbers; only the type is computed.
#[inline]
pub const fn div<L: DivBy<R>, R: UnitInternal>(lhs: L, rhs: R) -> L::Output {
    from_raw(raw(lhs) / raw(rhs))
}

/// Adds the stored numbers; only the type is computed.
#[inline]
pub const fn add<L: CombineBy<R, OpAdd>, R: UnitInternal>(lhs: L, rhs: R) -> L::Output {
    from_raw(raw(lhs) + raw(rhs))
}

/// Subtracts the stored numbers; only the type is computed.
#[inline]
pub const fn sub<L: CombineBy<R, OpSub>, R: UnitInternal>(lhs: L, rhs: R) -> L::Output {
    from_raw(raw(lhs) - raw(rhs))
}

/// The remainder of the stored numbers; only the type is computed.
#[inline]
pub const fn rem<L: CombineBy<R, OpRem>, R: UnitInternal>(lhs: L, rhs: R) -> L::Output {
    from_raw(raw(lhs) % raw(rhs))
}
