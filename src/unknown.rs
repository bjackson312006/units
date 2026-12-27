//! Module for [UnknownUnit]. 
//! 
//! Please see the docs on [UnknownUnit].

use core::marker::PhantomData;
use crate::internal::{self, CombineBy, Dimension, DivBy, MulBy, OpAdd, OpRem, OpSub, Operand, Raw, Scale};

/// This is a type that may be returned by the type system when no unit exists to express the result of an operation.
/// 
/// The `D` parameter (a [`Dimension`]) expresses the dimension of the result (e.g., `Voltage`, `Current`), and the `S` parameter (a [`Scale`]) expresses the scale
/// of the result (e.g., `Exp<...>`, `ExpNeg<...>`, `Add<Exp<...>, ExpNeg<...>>`).
/// 
/// You can keep using this type in arithmetic. The type system still tracks its dimension and scale, so if you end up with something that does have
/// a unit, you will get that unit back:
/// ```rust
/// use units::*;
///
/// // `Ohms * Volts` doesn't have a unit, but dividing it by `Volts` gives you `Ohms`.
/// let (r1, tap, vref) = (Ohms::new(10_000.0), Volts::new(0.25), Volts::new(1.25));
/// let r2: Ohms = (r1 * tap) / (vref - tap);
/// assert_eq!(r2, Ohms::new(2_500.0));
///
/// // Same goes for `Volts * Volts`.
/// let p: Watts = Volts::new(3.0) * Volts::new(3.0) / Ohms::new(2.0);
/// assert_eq!(p, Watts::new(4.5));
/// ```
/// 
/// If this type is your final result, you generally have two options:
/// 1. You can call a conversion method on one of the operands such that the output becomes a valid unit. This guarantees that the operation result is valid.
/// 2. If you do not want to call a conversion method, you can unwrap the raw `f32` result via the zero-cost [`UnknownUnit::into_f32`] method.
///    Note that when you do this, it is up to you to manually interpret the meaning of the operation result, since it is now just typed as an `f32`.
/// 
/// The examples below demonstrate when the type system might return this type. The first example provides a scenario where the operation result is
/// valid, but just doesn't correspond to a conventional unit. In that case, it is typically okay to use `.into_f32()` if you are okay with manually
/// interpreting the meaning of the result. The second example provides a scenario where the operation result is a meaningless number. In that case, you probably
/// shouldn't use `.into_f32()` (though you still can if you really want to).
/// 
/// # Examples That Return This Type
/// 
/// ### Example 1 (Valid result)
/// ```rust,ignore
/// let v = Kiloamps::new(12.0) * Hectoohms::new(123.43);
/// ```
/// In this example, `v` will be of type `UnknownUnit<Voltage, Exp<5>>`, meaning `Volts ⋅ 10⁵`. This is because there is no
/// SI prefix for 10⁵, so there is no dedicated type for this result. Despite that, this is still technically a valid voltage. It is just
/// scaled in a way that is not represented by a standard unit.
/// 
/// To convert this to a normal type, you can call a conversion method on one of the operands:
/// ```rust,ignore
/// let v = Kiloamps::new(12.0) * Hectoohms::new(123.43).into_milliohms();
/// // `v` will be of type `Volts`
/// ```
/// 
/// Or, because this result is not inherently invalid, you can convert it to a raw `f32` if you wish. This allows you to still use
/// the value, though you must manually track the "meaning" of the value (in this case, it is a voltage scaled by 10⁵).
/// ```rust,ignore
/// let v = (Kiloamps::new(12.0) * Hectoohms::new(123.43)).into_f32();
/// // `v` will be of type `f32`
/// ```
/// 
/// 
/// 
/// ### Example 2 (Invalid Result)
/// ```rust,ignore
/// let v = Microvolts::new(13.0) + Millivolts::new(124.3);
/// ```
/// In this example, `v` will be of type `UnknownUnit<Voltage, Add<ExpNeg<6>, ExpNeg<3>>>`. `D` is just `Voltage`, which reflects the fact
/// that both operands use the same dimension. However, `S` is `Add<ExpNeg<6>, ExpNeg<3>>`, which reflects the fact that each operand uses a different
/// scale (Micro versus Milli). Obviously, this is a meaningless value, because you are adding together two values with different prefixes.
/// 
/// To get a result with a normal type, you just need to explicitly convert one of the operands to the unit of the other:
/// ```rust,ignore
/// let v = Microvolts::new(13.0) + Millivolts::new(124.3).into_microvolts();
/// // `v` will be of type `Microvolts`
/// ```
/// 
/// On the other hand, you probably should NOT just do this:
/// ```rust,ignore
/// let v = (Microvolts::new(13.0) + Millivolts::new(124.3)).into_f32(); // don't do this
/// // `v` will be of type `f32`
/// ```
/// This makes it so that you can use the result as an `f32`. However, as mentioned, this is a meaningless value. Of course, this option
/// is still here if you really really want to use the result.
/// 
/// Since this value is meaningless, using it in more arithmetic will never give you a normal unit. You will always get another [`UnknownUnit`]:
/// ```rust,compile_fail,E0308
/// # use units::*;
/// let v: Volts = (Microvolts::new(13.0) + Millivolts::new(124.3)) * Volts::new(1.0) / Millivolts::new(1.0);
/// ```
/// The same thing happens if you multiply/divide units with an offset (e.g., [`Celsius`](crate::Celsius)) in a way that depends on where zero is, such as
/// taking the ratio of two temperatures in °C. You should convert to [`Kelvin`](crate::Kelvin) first if you need to do that.
#[repr(transparent)]
pub struct UnknownUnit<D: Dimension, S: Scale>(f32, PhantomData<fn() -> (D, S)>);

impl<D: Dimension, S: Scale> UnknownUnit<D, S> {
    /// Unwraps this result into a raw `f32`.
    /// 
    /// By calling this, you are "acknowledging" that whatever operation you've written to produce this type is valid. Beyond this
    /// point, it is up to you to manually track the meaning of this raw `f32`.
    #[inline]
    #[must_use]
    pub const fn into_f32(self) -> f32 {
        self.0
    }
}

/// Arithmetic. If the result has a real unit, these return that unit. Otherwise, they return another [`UnknownUnit`].
impl<D: Dimension, S: Scale> UnknownUnit<D, S> {
    /// `self + rhs` but usable in `const`. `rhs` can be any unit, a plain `f32`, or another [`UnknownUnit`].
    #[inline]
    #[must_use]
    pub const fn add<R: Operand>(self, rhs: R) -> <Self as CombineBy<R, OpAdd>>::Output
    where
        Self: CombineBy<R, OpAdd>,
    {
        internal::add(self, rhs)
    }

    /// `self - rhs` but usable in `const`. `rhs` can be any unit, a plain `f32`, or another [`UnknownUnit`].
    #[inline]
    #[must_use]
    pub const fn sub<R: Operand>(self, rhs: R) -> <Self as CombineBy<R, OpSub>>::Output
    where
        Self: CombineBy<R, OpSub>,
    {
        internal::sub(self, rhs)
    }

    /// `self % rhs` but usable in `const`. `rhs` can be any unit, a plain `f32`, or another [`UnknownUnit`].
    #[inline]
    #[must_use]
    pub const fn rem<R: Operand>(self, rhs: R) -> <Self as CombineBy<R, OpRem>>::Output
    where
        Self: CombineBy<R, OpRem>,
    {
        internal::rem(self, rhs)
    }

    /// `-self` but usable in `const`.
    #[inline]
    #[must_use]
    pub const fn neg(self) -> Self {
        Self(-self.0, PhantomData)
    }

    /// `self * rhs` but usable in `const`. `rhs` can be any unit, a plain `f32`, or another [`UnknownUnit`].
    #[inline]
    #[must_use]
    pub const fn mul<R: Operand>(self, rhs: R) -> <Self as MulBy<R>>::Output
    where
        Self: MulBy<R>,
    {
        internal::mul(self, rhs)
    }

    /// `self / rhs` but usable in `const`. `rhs` can be any unit, a plain `f32`, or another [`UnknownUnit`].
    #[inline]
    #[must_use]
    pub const fn div<R: Operand>(self, rhs: R) -> <Self as DivBy<R>>::Output
    where
        Self: DivBy<R>,
    {
        internal::div(self, rhs)
    }
}

impl<D: Dimension, S: Scale> core::ops::Neg for UnknownUnit<D, S> {
    type Output = Self;
    #[inline]
    fn neg(self) -> Self {
        Self(-self.0, PhantomData)
    }
}

/// Implements an operator for when `UnknownUnit` is on the left, and for when it's on the right of an `f32`. (The unit types already accept an `UnknownUnit` on the right).
macro_rules! operators {
    ($($op:ident, $method:ident => $output:ident<$($tag:ident)?>;)*) => {$(
        impl<D: Dimension, S: Scale, R: Operand> core::ops::$op<R> for UnknownUnit<D, S>
        where
            Self: $output<R $(, $tag)?>,
        {
            type Output = <Self as $output<R $(, $tag)?>>::Output;
            #[inline]
            fn $method(self, rhs: R) -> Self::Output {
                internal::$method(self, rhs)
            }
        }

        impl<D: Dimension, S: Scale> core::ops::$op<UnknownUnit<D, S>> for f32
        where
            f32: $output<UnknownUnit<D, S> $(, $tag)?>,
        {
            type Output = <f32 as $output<UnknownUnit<D, S> $(, $tag)?>>::Output;
            #[inline]
            fn $method(self, rhs: UnknownUnit<D, S>) -> Self::Output {
                internal::$method(self, rhs)
            }
        }
    )*};
}
operators! {
    Add, add => CombineBy<OpAdd>;
    Sub, sub => CombineBy<OpSub>;
    Rem, rem => CombineBy<OpRem>;
    Mul, mul => MulBy<>;
    Div, div => DivBy<>;
}

// This is written out so we don't need Copy on the generic params.
impl<D: Dimension, S: Scale> Clone for UnknownUnit<D, S> {
    #[inline]
    fn clone(&self) -> Self {
        *self
    }
}

impl<D: Dimension, S: Scale> Copy for UnknownUnit<D, S> {}

// SAFETY: `#[repr(transparent)]` over `f32`.
unsafe impl<D: Dimension, S: Scale> Raw for UnknownUnit<D, S> {}

/// Types that express the operations making up `Dimension` and/or `Scale` in an [`UnknownUnit`].
pub mod ops {
    use super::*;

    /// Represents `A * B` in the type parameters of an [`UnknownUnit`].
    pub struct Mul<A, B>(PhantomData<fn() -> (A, B)>);

    /// Represents `A / B` in the type parameters of an [`UnknownUnit`].
    pub struct Div<A, B>(PhantomData<fn() -> (A, B)>);

    /// Represents `A + B` in the type parameters of an [`UnknownUnit`].
    pub struct Add<A, B>(PhantomData<fn() -> (A, B)>);

    /// Represents `A - B` in the type parameters of an [`UnknownUnit`].
    pub struct Sub<A, B>(PhantomData<fn() -> (A, B)>);

    /// Represents `A % B` in the type parameters of an [`UnknownUnit`].
    pub struct Rem<A, B>(PhantomData<fn() -> (A, B)>);
}