//! The machinery behind the unit types.
//!
//! Everything here is `pub` only because bounds on public items have to name
//! it. Nothing in this module is meant to be used directly.
//!
//! Only associated types and consts drive the type-level work. Trait *methods*
//! can't be called in `const fn` on stable Rust, so every operation is a free
//! `const fn` that moves the `f32` in and out of the newtype with [`raw`] and
//! [`from_raw`].

use crate::unknown::{ops::{Sub, Mul, Div, Rem, Add}, UnknownUnit};

/// A scale marker: [`Exp`], [`ExpNeg`], or one the macro generates for a scale
/// that isn't a power of ten. Only the type matters; the conversion factors
/// are computed by the macro and written into each conversion method.
pub trait Scale {}

/// Exactly `10^E` times the coherent SI unit (`Exp<3>` is kilo). Negative
/// exponents are [`ExpNeg`].
///
/// Powers of ten are what make `µA × kΩ = mV` work: multiplying two values
/// adds their exponents, and the result is looked up by exponent.
///
/// The sign is in the type rather than the const argument because
/// rust-analyzer can't evaluate a negative const argument when the target's
/// pointer size differs from the host's (any 32-bit microcontroller). It then
/// can't tell `Exp<-3>` from `Exp<0>`, and every product's type shows as
/// unknown in the IDE. Non-negative literals need no evaluation.
pub struct Exp<const E: u8>;

impl<const E: u8> Scale for Exp<E> {}

/// Exactly `10^-E` times the coherent SI unit (`ExpNeg<3>` is milli). See
/// [`Exp`] for why the sign is part of the type.
pub struct ExpNeg<const E: u8>;

impl<const E: u8> Scale for ExpNeg<E> {}

/// A type that is `#[repr(transparent)]` over `f32`: every unit type, `f32`
/// itself and [`UnknownUnit`]. [`raw`] and [`from_raw`] work on these.
///
/// # Safety
/// `Self` must be `#[repr(transparent)]` over `f32`, so [`raw`] and
/// [`from_raw`] can reinterpret it.
pub unsafe trait Raw: Copy {}

/// Trait for types that are a unit: they have a dimension and a scale, so
/// they can be operands of `+ - * / %`.
///
/// [`UnknownUnit`] is [`Raw`] but deliberately not a unit, so it can't be an
/// operand: it has to be acknowledged with `.into_f32()` first.
///
/// See [`Unit`] for the public (sealed) marker trait.
#[diagnostic::on_unimplemented(
    message = "`{Self}` is not a unit type",
    label = "not a unit",
    note = "an `UnknownUnit` has to be acknowledged with `.into_f32()` before it can be used again; other dimensionless factors must be plain `f32`"
)]
pub trait UnitInternal: Raw {
    type Dim;
    type Scale: Scale;
    const SYMBOL: &'static str;
}

// The lookup tables below are total: the macro emits an impl for every
// combination an operation can produce. Combinations with no declared
// relation or unit resolve to `Product`, `Quotient`, `Sum`, `Difference` or
// `Remainder`, and from
// there to an `UnknownUnit`, instead of failing to compile.

/// Reverse lookup: the type of quantity `Self` at scale `S`. Combinations
/// with no declared unit give an [`UnknownUnit`].
pub trait Named<S> {
    type T: Raw;
}

/// The scale of `Self × R`: the exact product, or [`Product<Self, R>`].
pub trait ScaleMul<R> {
    type Output;
}

/// The scale of `Self / R`: the exact quotient, or [`Quotient<Self, R>`].
pub trait ScaleDiv<R> {
    type Output;
}

/// The quantity of `Self × R`: a declared relation, or [`Product<Self, R>`].
pub trait MulDim<R> {
    type Output;
}

/// The quantity of `Self / R`: a declared relation, or [`Quotient<Self, R>`].
pub trait DivDim<R> {
    type Output;
}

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
pub trait CombineDim<R, Op> {
    type Output;
}

/// The scale of `Self op R` for `op` one of `+ - %`: `Self` if both are the
/// same, otherwise `Op::Of<Self, R>`.
pub trait CombineScale<R, Op> {
    type Output;
}

/// `L × R`: the three lookups (quantity, scale, unit type) in one bound.
pub trait MulBy<R: UnitInternal>: UnitInternal {
    type Output: Raw;
}

impl<L: UnitInternal, R: UnitInternal> MulBy<R> for L
where
    L::Dim: MulDim<R::Dim>,
    L::Scale: ScaleMul<R::Scale>,
    <L::Dim as MulDim<R::Dim>>::Output: Named<<L::Scale as ScaleMul<R::Scale>>::Output>,
{
    type Output =
        <<L::Dim as MulDim<R::Dim>>::Output as Named<<L::Scale as ScaleMul<R::Scale>>::Output>>::T;
}

/// `L / R`: the three lookups (quantity, scale, unit type) in one bound.
pub trait DivBy<R: UnitInternal>: UnitInternal {
    type Output: Raw;
}

impl<L: UnitInternal, R: UnitInternal> DivBy<R> for L
where
    L::Dim: DivDim<R::Dim>,
    L::Scale: ScaleDiv<R::Scale>,
    <L::Dim as DivDim<R::Dim>>::Output: Named<<L::Scale as ScaleDiv<R::Scale>>::Output>,
{
    type Output =
        <<L::Dim as DivDim<R::Dim>>::Output as Named<<L::Scale as ScaleDiv<R::Scale>>::Output>>::T;
}

/// `L op R` for `op` one of `+ - %` (chosen by `Op`): the same unit if both
/// operands are, otherwise an [`UnknownUnit`] with a [`Sum`], [`Difference`]
/// or [`Remainder`] quantity or scale.
pub trait CombineBy<R: UnitInternal, Op>: UnitInternal {
    type Output: Raw;
}

impl<L: UnitInternal, R: UnitInternal, Op> CombineBy<R, Op> for L
where
    L::Dim: CombineDim<R::Dim, Op>,
    L::Scale: CombineScale<R::Scale, Op>,
    <L::Dim as CombineDim<R::Dim, Op>>::Output: Named<<L::Scale as CombineScale<R::Scale, Op>>::Output>,
{
    type Output = <<L::Dim as CombineDim<R::Dim, Op>>::Output as Named<
        <L::Scale as CombineScale<R::Scale, Op>>::Output,
    >>::T;
}

impl<D, Op> CombineDim<D, Op> for D {
    type Output = D;
}

impl<S, Op> CombineScale<S, Op> for S {
    type Output = S;
}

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

impl<D> MulDim<Scalar> for D {
    type Output = D;
}

impl<D> DivDim<Scalar> for D {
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
