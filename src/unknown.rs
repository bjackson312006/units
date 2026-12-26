//! Module for [UnknownUnit]. 
//! 
//! Please see the docs on [UnknownUnit].

use core::marker::PhantomData;
use crate::internal::{Dimension, Raw, Scale};

/// This is a type that may be returned by the type system when no unit exists to express the result of an operation.
/// 
/// The `D` parameter (a [`Dimension`]) expresses the dimension of the result (e.g., `Voltage`, `Current`), and the `S` parameter (a [`Scale`]) expresses the scale
/// of the result (e.g., `Exp<...>`, `ExpNeg<...>`, `Add<Exp<...>, ExpNeg<...>>`).
/// 
/// When you receive this type from an operation, you generally have two options:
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