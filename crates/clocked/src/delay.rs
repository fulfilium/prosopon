//! The delay: the third primitive, which makes feedback well defined. Its one access, `feed`, reads the value the
//! last tick wrote before it writes the next, and always writes it.

use std::num::NonZeroUsize;

use crate::Reset;

/// A value carried from one tick to the next, starting at its rest value.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Prev<T> {
    rest: T,
    last: T,
}

impl<T: Copy> Prev<T> {
    #[must_use]
    pub const fn new(rest: T) -> Self {
        Self { rest, last: rest }
    }

    /// One tick of feedback, `(oₙ, zₙ) = f(zₙ₋₁)`: `f` is handed the previous tick's value and answers this tick's
    /// output and the value for the next. Several siblings read one delay by stepping inside `f`.
    pub fn feed<O>(&mut self, f: impl FnOnce(T) -> (O, T)) -> O {
        let (out, next) = f(self.last);
        self.last = next;
        out
    }
}

impl<T: Copy> Reset for Prev<T> {
    fn reset(&mut self) {
        self.last = self.rest;
    }
}

/// A delay of `len` ticks: [`Prev`] over a run of values. The values are taken once, at start, in a boxed slice, so a
/// store into them cannot be a store into the fields of the machine that holds it, and the compiler keeps those
/// fields in registers across a block.
#[derive(Clone)]
pub struct DelayLine<T> {
    rest: T,
    values: Box<[T]>,
    /// Below `values.len()`.
    at: usize,
}

impl<T: Copy> DelayLine<T> {
    /// `len` ticks long, every value at rest.
    #[must_use]
    pub fn new(len: NonZeroUsize, rest: T) -> Self {
        Self {
            rest,
            values: vec![rest; len.get()].into_boxed_slice(),
            at: 0,
        }
    }

    /// One tick, `(oₙ, xₙ) = f(xₙ₋ₗₑₙ)`: `f` is handed the value written `len` ticks ago and answers this tick's
    /// output and the value to write in its place.
    pub fn feed<O>(&mut self, f: impl FnOnce(T) -> (O, T)) -> O {
        let (out, next) = f(self.values[self.at]);
        self.values[self.at] = next;
        self.at = if self.at + 1 == self.values.len() {
            0
        } else {
            self.at + 1
        };
        out
    }
}

impl<T: Copy> Reset for DelayLine<T> {
    fn reset(&mut self) {
        self.values.fill(self.rest);
        self.at = 0;
    }
}
