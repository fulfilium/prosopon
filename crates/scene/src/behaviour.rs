//! Behaviours: values that are functions of time, `B a = T → a`, with no state and no rate. The time is one clock's,
//! so a behaviour is a function of [`Time<C>`](Time) for one `C`. A painter samples one at the time it draws, so a
//! play head or a falling meter shows the same value at a given time whether frames come at 60 or 120 Hz. Sampling on
//! a clock is `λn. b(tₙ)`, and it commutes with `map` and `map2`: the sampled stream of `b.map(f)` is `f` over the
//! sampled stream of `b`.

use std::cmp::Ordering;
use std::fmt;
use std::marker::PhantomData;
use std::ops::{Add, Sub};

use clocked::{Clock, Periodic, Tick};

/// A time that `C` shows, in seconds since `C` began. A time of one clock is no time of another, so a behaviour of the
/// sound card's time cannot be sampled at a window's:
///
/// ```compile_fail,E0308
/// use clocked::Clock;
/// use scene::{Behaviour, Time, time};
///
/// struct Card;
/// impl Clock for Card {}
/// struct Window;
/// impl Clock for Window {}
///
/// fn fading() -> Behaviour<impl Fn(Time<Card>) -> f64> {
///     time().map(|t| (Time::ZERO - t).exp())
/// }
/// fading().at(Time::<Window>::from_nanos(16_000_000));
/// ```
///
/// The one way from one clock to another is [`Time::across`]. Two runs of one program have the same types, so the
/// compiler does not tell a time of one run from a time of another.
pub struct Time<C> {
    seconds: f64,
    clock: PhantomData<fn() -> C>,
}

impl<C> Clone for Time<C> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<C> Copy for Time<C> {}
impl<C> PartialEq for Time<C> {
    fn eq(&self, other: &Self) -> bool {
        self.seconds == other.seconds
    }
}
impl<C> PartialOrd for Time<C> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        self.seconds.partial_cmp(&other.seconds)
    }
}
impl<C> fmt::Debug for Time<C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Time").field(&self.seconds).finish()
    }
}

impl<C: Clock> Time<C> {
    /// When the clock began.
    pub const ZERO: Self = Self::new(0.0);

    const fn new(seconds: f64) -> Self {
        Self {
            seconds,
            clock: PhantomData,
        }
    }

    /// The time of `tick`, `n / RATE`. The division is rounded once, so it is the nearest `f64` to the fraction.
    #[must_use]
    #[allow(clippy::cast_precision_loss)]
    pub fn of(tick: Tick<C>) -> Self
    where
        C: Periodic,
    {
        Self::new(tick.n() as f64 / f64::from(C::RATE))
    }

    /// The time `ns` nanoseconds after the clock began, as a display's clock gives it with a frame. The number does
    /// not say its clock, so name it here: `Time::<Window>::from_nanos(ns)`.
    #[must_use]
    #[allow(clippy::cast_precision_loss)]
    pub fn from_nanos(ns: u64) -> Self {
        Self::new(ns as f64 / 1e9)
    }

    /// The same moment on the clock `D`, given a reading of both clocks at one moment: as far from
    /// `there` as this is from `here`. A moment before `D` began is below zero. The pair turned round is the way back.
    /// Both clocks' seconds are taken to be equally long, so take a new pair as often as their drift matters. A
    /// browser's `getOutputTimestamp` gives such a pair, with `contextTime` in seconds and `performanceTime` in
    /// milliseconds.
    ///
    /// Two clocks that began together have the pair `(Time::ZERO, Time::ZERO)`, and with it tick 1 at 60 Hz is
    /// tick 2 at 120 Hz.
    #[must_use]
    pub fn across<D: Clock>(self, (here, there): (Self, Time<D>)) -> Time<D> {
        there + (self - here)
    }
}

/// The seconds from one time to another of the same clock. A time alone gives no number, since a number does not say
/// its clock: `t - Time::ZERO` is the seconds since the clock began.
impl<C> Sub for Time<C> {
    type Output = f64;
    fn sub(self, earlier: Self) -> f64 {
        self.seconds - earlier.seconds
    }
}

/// The time so many seconds later on the same clock.
impl<C: Clock> Add<f64> for Time<C> {
    type Output = Self;
    fn add(self, seconds: f64) -> Self {
        Self::new(self.seconds + seconds)
    }
}

/// A value at each time: the function `F` from the [`Time`] of one clock. It holds no state, so sampling it at one
/// time gives the same value whichever times were sampled before.
#[derive(Clone, Copy)]
pub struct Behaviour<F>(F);

impl<F> Behaviour<F> {
    /// The value at `t`.
    pub fn at<C, A>(&self, t: Time<C>) -> A
    where
        F: Fn(Time<C>) -> A,
    {
        (self.0)(t)
    }

    /// The value at `tick`'s time.
    pub fn sample<C: Periodic, A>(&self, tick: Tick<C>) -> A
    where
        F: Fn(Time<C>) -> A,
    {
        self.at(Time::of(tick))
    }

    /// `f` of the value, at every time.
    pub fn map<C, A, B>(self, f: impl Fn(A) -> B) -> Behaviour<impl Fn(Time<C>) -> B>
    where
        F: Fn(Time<C>) -> A,
    {
        Behaviour(move |t| f((self.0)(t)))
    }

    /// `f` of both values, at every time: the applicative's `liftA2`, so `a.map2(b, |f, x| f(x))` is `a <*> b`. The
    /// caller's `f` names what the two make.
    pub fn map2<C, A, B, O, G>(
        self,
        other: Behaviour<G>,
        f: impl Fn(A, B) -> O,
    ) -> Behaviour<impl Fn(Time<C>) -> O>
    where
        F: Fn(Time<C>) -> A,
        G: Fn(Time<C>) -> B,
    {
        Behaviour(move |t| f((self.0)(t), (other.0)(t)))
    }

    /// The same behaviour on the clock `D`, given a reading of both clocks at one moment: its value at a time of `D` is
    /// this one's at that moment, so `x.across(pair).at(t.across(pair))` is `x.at(t)`, up to the rounding of the two
    /// moves.
    pub fn across<C: Clock, D: Clock, A>(
        self,
        (here, there): (Time<C>, Time<D>),
    ) -> Behaviour<impl Fn(Time<D>) -> A>
    where
        F: Fn(Time<C>) -> A,
    {
        Behaviour(move |t: Time<D>| (self.0)(t.across((there, here))))
    }
}

/// The value `a` at every time.
pub fn pure<C, A: Clone>(a: A) -> Behaviour<impl Fn(Time<C>) -> A> {
    Behaviour(move |_| a.clone())
}

/// The time itself: every other behaviour is this, mapped and combined with `map2`.
#[must_use]
pub fn time<C>() -> Behaviour<impl Fn(Time<C>) -> Time<C>> {
    Behaviour(|t| t)
}
