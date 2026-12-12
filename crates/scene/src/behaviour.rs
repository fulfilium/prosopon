//! Behaviours: values that are functions of time, `B a = T → a`, with no state and no rate. A painter samples one at
//! the time it draws, so a play head or a falling meter shows the same value at a given time whether frames come at
//! 60 or 120 Hz. Sampling on a clock is `λn. b(tₙ)`, and it commutes with `map` and `map2`: the sampled stream of
//! `b.map(f)` is `f` over the sampled stream of `b`.

use clocked::{Periodic, Tick};

/// A time in seconds from the start of the run. Times made from equal fractions of a second are equal, whatever the
/// rate they come from: tick 1 at 60 Hz is tick 2 at 120 Hz.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct Time(f64);

impl Time {
    /// The start of the run.
    pub const ZERO: Time = Time(0.0);

    /// The time of `tick`, `n / RATE`. The division is rounded once, so it is the nearest `f64` to the fraction.
    #[must_use]
    #[allow(clippy::cast_precision_loss)]
    pub fn of<C: Periodic>(tick: Tick<C>) -> Self {
        Self(tick.n() as f64 / f64::from(C::RATE))
    }

    /// The time `ns` nanoseconds from the start, as a display's clock gives it with a frame.
    #[must_use]
    #[allow(clippy::cast_precision_loss)]
    pub fn from_nanos(ns: u64) -> Self {
        Self(ns as f64 / 1e9)
    }

    #[must_use]
    pub fn seconds(self) -> f64 {
        self.0
    }
}

/// A value at each time: the function `F` from [`Time`]. It holds no state, so sampling it at one time gives the same
/// value whichever times were sampled before.
#[derive(Clone, Copy)]
pub struct Behaviour<F>(F);

impl<A, F: Fn(Time) -> A> Behaviour<F> {
    /// The value at `t`.
    pub fn at(&self, t: Time) -> A {
        (self.0)(t)
    }

    /// The value at `tick`'s time.
    pub fn sample<C: Periodic>(&self, tick: Tick<C>) -> A {
        self.at(Time::of(tick))
    }

    /// `f` of the value, at every time.
    pub fn map<B>(self, f: impl Fn(A) -> B) -> Behaviour<impl Fn(Time) -> B> {
        Behaviour(move |t| f((self.0)(t)))
    }

    /// `f` of both values, at every time: the applicative's `liftA2`, so `a.map2(b, |f, x| f(x))` is `a <*> b`. The
    /// caller's `f` names what the two make.
    pub fn map2<B, C, G: Fn(Time) -> B>(
        self,
        other: Behaviour<G>,
        f: impl Fn(A, B) -> C,
    ) -> Behaviour<impl Fn(Time) -> C> {
        Behaviour(move |t| f((self.0)(t), (other.0)(t)))
    }
}

/// The value `a` at every time.
pub fn pure<A: Clone>(a: A) -> Behaviour<impl Fn(Time) -> A> {
    Behaviour(move |_| a.clone())
}

/// The time itself: every other behaviour is this, mapped and combined with `map2`.
#[must_use]
pub fn time() -> Behaviour<impl Fn(Time) -> Time> {
    Behaviour(|t| t)
}
