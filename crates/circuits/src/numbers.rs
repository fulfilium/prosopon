//! Numbers as the set of a circuit: `f32` and `f64`, with `+ - * /`, [`sqrt`](Signal::sqrt), [`sum`](Signal::sum) and
//! comparisons, and what goes from one to the other. The names here are those of the crate with this set in them.

mod coded;
mod exponent;
pub(crate) mod operations;
mod powers;

use std::ops;

use clocked::Clock;

use crate::signal::Given;
use crate::spans::Spans;
use operations::{Arithmetic, Comparison, Narrow, Sign, Wide};

pub use exponent::{exponent, scale};
pub use operations::{Numbers, Numeric};

/// A [`Circuit`](crate::Circuit) over numbers.
pub type Circuit<F> = crate::Circuit<Numbers, F>;
/// A [`Sheet`](crate::Sheet) for numbers.
pub type Sheet<'p> = crate::Sheet<'p, Numbers>;
/// A [`Signal`](crate::Signal) of numbers, or of truths about them.
pub type Signal<'p, C, K, const N: usize = 1> = crate::Signal<'p, Numbers, C, K, N>;

impl<'p, C: Clock, K: Numeric, const N: usize> Signal<'p, C, K, N> {
    fn compared(
        self,
        comparison: Comparison,
        y: impl Given<'p, Numbers, C, K, N>,
    ) -> Signal<'p, C, bool, N> {
        self.with(y, |x, y| K::compared(comparison, x, y))
    }

    /// Whether it is below `y`, `<`.
    #[must_use]
    pub fn below(self, y: impl Given<'p, Numbers, C, K, N>) -> Signal<'p, C, bool, N> {
        self.compared(Comparison::Below, y)
    }

    /// Whether it is above `y`, `>`.
    #[must_use]
    pub fn above(self, y: impl Given<'p, Numbers, C, K, N>) -> Signal<'p, C, bool, N> {
        self.compared(Comparison::Above, y)
    }

    #[must_use]
    pub fn sqrt(self) -> Self {
        self.apply(|x| K::arithmetic(Arithmetic::Root(x)))
    }

    /// The sum of all places, down each of eight lanes and then across them, as `clocked::Together` adds.
    #[must_use]
    pub fn sum(self) -> Signal<'p, C, K> {
        self.sums(&Spans::whole())
    }

    /// The [`sum`](Self::sum) of each run.
    #[must_use]
    pub fn sums<const FEW: usize>(self, spans: &Spans<N, FEW>) -> Signal<'p, C, K, FEW> {
        self.across(spans, |x| K::arithmetic(Arithmetic::Sum(x)))
    }
}

impl<'p, C: Clock, const N: usize> Signal<'p, C, f32, N> {
    /// The same number as an `f64`.
    #[must_use]
    pub fn wide(self) -> Signal<'p, C, f64, N> {
        self.apply(Wide::OfNarrow)
    }
}

impl<'p, C: Clock, const N: usize> Signal<'p, C, f64, N> {
    /// The nearest `f32`.
    #[must_use]
    pub fn narrow(self) -> Signal<'p, C, f32, N> {
        self.apply(Narrow::OfWide)
    }

    /// The largest whole number that is not above it.
    #[must_use]
    pub fn floor(self) -> Self {
        self.apply(Wide::Floor)
    }

    /// The power of two in it, as the function [`exponent`].
    #[must_use]
    pub fn exponent(self) -> Self {
        self.apply(Wide::Exponent)
    }

    /// It times two to the `n`, as the function [`scale`].
    #[must_use]
    pub fn scale(self, n: impl Given<'p, Numbers, C, f64, N>) -> Self {
        self.with(n, Wide::Scale)
    }
}

macro_rules! operator {
    ($($operator:ident $call:ident $operation:ident,)+) => {$(
        impl<C: Clock, K: Numeric, const N: usize> ops::$operator for Signal<'_, C, K, N> {
            type Output = Self;

            fn $call(self, y: Self) -> Self {
                self.with(y, |x, y| K::arithmetic(Arithmetic::Of(Sign::$operation, x, y)))
            }
        }
        operator!(f32: $operator $call $operation);
        operator!(f64: $operator $call $operation);
    )+};
    ($kind:ident: $operator:ident $call:ident $operation:ident) => {
        impl<C: Clock, const N: usize> ops::$operator<$kind> for Signal<'_, C, $kind, N> {
            type Output = Self;

            fn $call(self, y: $kind) -> Self {
                self.with(y, |x, y| $kind::arithmetic(Arithmetic::Of(Sign::$operation, x, y)))
            }
        }

        impl<'p, C: Clock, const N: usize> ops::$operator<Signal<'p, C, $kind, N>> for $kind {
            type Output = Signal<'p, C, $kind, N>;

            fn $call(self, y: Self::Output) -> Self::Output {
                ops::$operator::$call(y.like(self), y)
            }
        }
    };
}
operator! {
    Add add Add,
    Sub sub Subtract,
    Mul mul Multiply,
    Div div Divide,
}
