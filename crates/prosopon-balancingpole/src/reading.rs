//! A value with the time at which it was true, and what one clock knows of the times of another.

use clocked::Clock;
use scene::Time;

/// A moment as clock `C` knows it: at `at`, give or take `off` seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moment<C> {
    pub at: Time<C>,
    pub off: f64,
}

impl<C> Moment<C> {
    /// What was true at this moment.
    pub const fn of<T>(self, value: T) -> Reading<C, T> {
        Reading { when: self, value }
    }
}

/// A sample of a function of time: a value, and when it was true. Whoever takes the value out says how
/// old it may be ([`Reading::within`]); [`Reading::map`] changes it and keeps its time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reading<C, T> {
    when: Moment<C>,
    value: T,
}

/// A value as old as the reader takes it, or older, and then the reader does not have it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Age<T> {
    Fresh(T),
    TooOld,
}

/// One turn of a part.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Turn<T> {
    Done(T),
    Missed,
}

impl<C: Clock + Copy, T> Reading<C, T> {
    /// What the part that owns the clock `C` read at `at`.
    pub const fn new(at: Time<C>, value: T) -> Self {
        Moment { at, off: 0.0 }.of(value)
    }

    pub const fn when(&self) -> Moment<C> {
        self.when
    }

    /// The value, if it was true at most `most` seconds before `now`. A time that is badly known counts as older.
    pub fn within(self, now: Time<C>, most: f64) -> Age<T> {
        if now - self.when.at + self.when.off <= most {
            Age::Fresh(self.value)
        } else {
            Age::TooOld
        }
    }

    pub fn map<U>(self, f: impl FnOnce(T) -> U) -> Reading<C, U> {
        self.when.of(f(self.value))
    }

    /// The same reading on another clock.
    #[must_use]
    pub fn on<D: Clock + Copy>(self, map: &ClockMap<C, D>) -> Reading<D, T> {
        let Moment { at, off } = map.moment(self.when.at);
        Moment {
            at,
            off: off + self.when.off,
        }
        .of(self.value)
    }
}

impl<C, T> Reading<C, Turn<T>> {
    /// What was read, unless the turn was missed.
    pub fn done(self) -> Option<Reading<C, T>> {
        match self.value {
            Turn::Done(value) => Some(self.when.of(value)),
            Turn::Missed => None,
        }
    }
}

/// `there`, a time of clock `A`, was no earlier than `from` and no later than `to` on clock `B`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pair<A, B> {
    pub there: Time<A>,
    pub from: Time<B>,
    pub to: Time<B>,
}

/// Two clocks differ by at most so many seconds in each second.
pub const DRIFT: f64 = 1.0 / 400.0;

/// How many pairs a map keeps.
const KEPT: usize = 16;

/// What clock `B` knows of the times of clock `A`: the newest pairs, never none. Each pair gives an interval for every
/// time, and what is known is the intersection of them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClockMap<A, B> {
    pairs: [Pair<A, B>; KEPT],
}

impl<A: Clock + Copy, B: Clock + Copy> ClockMap<A, B> {
    /// Two clocks that were started together.
    #[must_use]
    pub const fn together() -> Self {
        Self {
            pairs: [Pair {
                there: Time::ZERO,
                from: Time::ZERO,
                to: Time::ZERO,
            }; KEPT],
        }
    }

    /// Learn a pair. It takes the place of the oldest, unless it is older still.
    pub fn meet(&mut self, pair: Pair<A, B>) {
        let mut newest = pair;
        for kept in &mut self.pairs {
            if kept.there < newest.there {
                std::mem::swap(kept, &mut newest);
            }
        }
    }

    /// When the time `there` of `A` is on `B`. Later times give later moments.
    #[must_use]
    pub fn moment(&self, there: Time<A>) -> Moment<B> {
        let (from, to) =
            self.pairs
                .iter()
                .fold((f64::NEG_INFINITY, f64::INFINITY), |(from, to), pair| {
                    let gap = there - pair.there;
                    let slack = gap.abs() * DRIFT;
                    (
                        from.max(pair.from - Time::ZERO + gap - slack),
                        to.min(pair.to - Time::ZERO + gap + slack),
                    )
                });
        Moment {
            at: Time::ZERO + f64::midpoint(from, to),
            off: (to - from) / 2.0,
        }
    }
}
