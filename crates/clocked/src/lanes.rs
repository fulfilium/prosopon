//! Many equal circuits in columns: a circuit written over any [`Scalar`] is one circuit at `f32` and eight at
//! [`Lanes`], and [`Together`] steps a slice of either on one input.

use std::iter::Sum;
use std::ops::{Add, AddAssign, Mul, MulAssign, Sub, SubAssign};

use crate::wiring::{Hears, Placed, Wire, Wiring};
use crate::{Circuit, Tick};

/// What a circuit that is written once for one and for eight computes with, as `f32` and [`Lanes`]. It has no way to
/// compare or to reach another lane, so each lane of a circuit at `Lanes` is that circuit at `f32`.
pub trait Scalar:
    Copy + From<f32> + Add<Output = Self> + Sub<Output = Self> + Mul<Output = Self>
{
}

impl<X> Scalar for X where X: Copy + From<f32> + Add<Output = X> + Sub<Output = X> + Mul<Output = X> {}

/// Eight numbers, a function from a lane to its `f32`: `(a + b)[i] = a[i] + b[i]`, and so for each operation. A circuit
/// whose fields are `Lanes` is eight circuits whose equal fields lie side by side.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lanes(pub [f32; 8]);

/// The same number in every lane.
impl From<f32> for Lanes {
    #[inline]
    fn from(x: f32) -> Self {
        Self([x; 8])
    }
}

macro_rules! lane_by_lane {
    ($($operation:ident $name:ident $assign:ident),*) => {$(
        impl $operation for Lanes {
            type Output = Self;
            #[inline]
            fn $name(mut self, other: Self) -> Self {
                for (a, b) in self.0.iter_mut().zip(other.0) {
                    a.$assign(b);
                }
                self
            }
        }
    )*};
}
lane_by_lane!(Add add add_assign, Sub sub sub_assign, Mul mul mul_assign);

/// Apart from the loop that fills `lanes`: compiled together with it, the lanes are held in another order and shuffled at
/// every turn, which made the looper's strings about a quarter slower.
#[inline(never)]
fn across(lanes: Lanes) -> f32 {
    lanes.0.iter().sum()
}

/// Each lane is added down the iterator, and then the eight sums are added from lane 0 to lane 7. Floating-point addition
/// does not associate, so another order is another sum. Each addition starts from -0.0, which changes no number it is added
/// to, as the sum of `f32`s in `std` does.
impl Sum<Lanes> for f32 {
    #[inline]
    fn sum<I: Iterator<Item = Lanes>>(lanes: I) -> f32 {
        let mut total = Lanes::from(-0.0);
        for lane in lanes {
            total = total + lane;
        }
        across(total)
    }
}

/// The product of a slice's circuits, which the program holds and may hand over in parts. Each circuit of the slice takes
/// the same input, and the output is the sum of theirs, in the order of `f32`'s [`Sum`] over them. Over circuits at `f32`
/// that is the slice's order; over circuits at [`Lanes`] it is down each lane and then across the eight.
pub struct Together<'m, M>(pub &'m mut [M]);

impl<M> Circuit for Together<'_, M>
where
    M: Circuit,
    for<'t> M::In<'t>: Copy,
    f32: Sum<M::Out>,
{
    type Clock = M::Clock;
    type In<'t> = M::In<'t>;
    type Out = f32;
    #[inline]
    fn step(&mut self, tick: Tick<Self::Clock>, input: Self::In<'_>) -> f32 {
        self.0
            .iter_mut()
            .map(|circuit| circuit.step(tick, input))
            .sum()
    }

    fn wiring(&self) -> Wiring {
        let parts = self.0.iter().enumerate().map(|(at, part)| Placed {
            name: at.to_string(),
            hears: Hears::Same,
            wiring: part.wiring(),
        });
        let out = (0..self.0.len()).map(Wire::Part).collect();
        Wiring::parts::<Self>(&[], parts.collect(), out)
    }
}
