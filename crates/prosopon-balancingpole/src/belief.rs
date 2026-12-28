//! What the toy believes: a function of the set of readings of the last second and of the state that those before them left.
//! In which order they came is not part of it.

use std::collections::VecDeque;

use scene::Time;

use crate::parts::{Angle, Picture, Push};
use crate::reading::{Age, ClockMap, Moment, Pair, Reading};
use crate::world::{Body, Cart, Motor, Pole, Touch};

/// A reading older than this many seconds is refused.
pub const WINDOW: f64 = 1.0;
/// A reading is settled so long after the window has closed, since a new pair of times may still move it a little.
const SLACK: f64 = 0.05;
/// A reading whose time is known no better than this many seconds corrects nothing.
const BLUR: f64 = 0.02;
/// More readings than a window holds: 1000 of the motor, 200 of the angle and 30 of the picture in each second.
const ROOM: usize = 1600;

/// How much of the gap between the belief and a sighting is taken over, for the value and for its speed.
struct Trust {
    value: f64,
    speed: f64,
}
const LEAN: Trust = Trust {
    value: 0.5,
    speed: 0.15,
};
const PLACE: Trust = Trust {
    value: 0.6,
    speed: 0.3,
};

/// What a reading says, each on the clock of the part that made it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Seen {
    /// From then on the motor did this.
    Did(Reading<Push, Motor>),
    Lean(Reading<Angle, f64>),
    Place(Reading<Picture, f64>),
}

/// A pair of times, from one of the two parts that the belief hears.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Met {
    Angle(Pair<Angle, Push>),
    Picture(Pair<Picture, Push>),
}

/// The pole and the cart as they are believed to be now, each with the time of the last sighting that it rests on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Belief {
    pub pole: Reading<Push, Pole>,
    pub cart: Reading<Push, Cart>,
    /// What the newest of the pictures heard so far showed: where the cart was.
    pub sight: Reading<Push, f64>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum What {
    Did(Motor),
    Lean(f64),
    Place(f64),
}

#[derive(Clone, Copy, Debug)]
struct Entry {
    seen: Seen,
    placed: Reading<Push, What>,
    after: State,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct State {
    pub(crate) at: Time<Push>,
    pub(crate) body: Body,
    pub(crate) motor: Motor,
    pub(crate) told: Time<Push>,
    pub(crate) lean_seen: Moment<Push>,
    pub(crate) sight: Reading<Push, f64>,
}

impl Entry {
    /// Earlier first, and at one time the motor, the lean, the place. No part makes two readings at one time.
    fn order(&self) -> (Time<Push>, u8) {
        let kind = match self.seen {
            Seen::Did(_) => 0,
            Seen::Lean(_) => 1,
            Seen::Place(_) => 2,
        };
        (self.placed.when().at, kind)
    }
}

impl State {
    pub(crate) fn until(mut self, to: Time<Push>) -> Self {
        while self.at < to {
            let left = to - self.at;
            let dt = left.min(0.001);
            self.body = self
                .body
                .after(self.motor.after(self.at - self.told), Touch::NONE, dt);
            self.at = if left > dt { self.at + dt } else { to };
        }
        self
    }

    pub(crate) fn take(self, placed: Reading<Push, What>) -> Self {
        let when = placed.when();
        let mut state = self.until(when.at);
        match placed.within(when.at, BLUR) {
            Age::Fresh(What::Did(motor)) => {
                state.motor = motor;
                state.told = when.at;
            }
            Age::Fresh(What::Lean(lean)) => {
                let Pole { lean: was, spin } = state.body.pole;
                let (lean, spin) = LEAN.correct(was, spin, lean, when.at - state.lean_seen.at);
                state.body.pole = Pole { lean, spin };
                state.lean_seen = when;
            }
            Age::Fresh(What::Place(seen)) => {
                let Cart { place: was, speed } = state.body.cart;
                let (place, speed) =
                    PLACE.correct(was, speed, seen, when.at - state.sight.when().at);
                state.body.cart = Cart { place, speed };
                state.sight = when.of(seen);
            }
            Age::TooOld => {}
        }
        state
    }
}

impl Trust {
    fn correct(&self, value: f64, speed: f64, seen: f64, since: f64) -> (f64, f64) {
        let gap = seen - value;
        (
            value + self.value * gap,
            speed + self.speed * gap / since.clamp(0.005, 0.1),
        )
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Maps {
    pub(crate) angle: ClockMap<Angle, Push>,
    pub(crate) picture: ClockMap<Picture, Push>,
}

impl Maps {
    pub(crate) fn place(&self, seen: Seen) -> Reading<Push, What> {
        match seen {
            Seen::Did(motor) => motor.map(What::Did),
            Seen::Lean(lean) => lean.on(&self.angle).map(What::Lean),
            Seen::Place(place) => place.on(&self.picture).map(What::Place),
        }
    }
}

/// It is a function of two sets, the pairs of times and the readings, and hears each member once. A pair has to come before
/// the readings that it places are settled. A clock from which no pair came for twenty seconds is known so badly that
/// the next pair may move a reading by more than [`SLACK`], and then the order counts.
pub struct Estimate {
    maps: Maps,
    settled: State,
    /// The readings since `settled`, in their order.
    window: VecDeque<Entry>,
    /// So many of them, from the first, have the right state after them.
    folded: usize,
    refused: u64,
}

impl Estimate {
    /// `body` is how the pole was put there when the clocks were started.
    #[must_use]
    pub fn new(body: Body) -> Self {
        let start = Moment {
            at: Time::ZERO,
            off: 0.0,
        };
        Self {
            maps: Maps {
                angle: ClockMap::together(),
                picture: ClockMap::together(),
            },
            settled: State {
                at: start.at,
                body,
                motor: Motor::Brake,
                told: start.at,
                lean_seen: start,
                sight: start.of(body.cart.place),
            },
            window: VecDeque::with_capacity(ROOM),
            folded: 0,
            refused: 0,
        }
    }

    /// Take a reading into the set, or refuse it when it is older than the window.
    pub fn hear(&mut self, now: Time<Push>, seen: Seen) {
        let placed = self.maps.place(seen);
        match placed.within(now, WINDOW) {
            Age::Fresh(_) => {
                let entry = Entry {
                    seen,
                    placed,
                    after: self.settled,
                };
                let at = self
                    .window
                    .partition_point(|other| other.order() < entry.order());
                self.window.insert(at, entry);
                self.folded = self.folded.min(at);
            }
            Age::TooOld => self.refused += 1,
        }
    }

    /// How many readings came when their second was over.
    #[must_use]
    pub const fn refused(&self) -> u64 {
        self.refused
    }

    /// Take a pair of times into its set. It may move each reading that came over that clock, so all are placed again,
    /// and folded again from the first that moved.
    pub fn know(&mut self, met: Met) {
        match met {
            Met::Angle(pair) => self.maps.angle.meet(pair),
            Met::Picture(pair) => self.maps.picture.meet(pair),
        }
        for at in 0..self.window.len() {
            let placed = self.maps.place(self.window[at].seen);
            let moved = placed != self.window[at].placed;
            self.window[at].placed = placed;
            let mut to = at;
            while to > 0 && self.window[to].order() < self.window[to - 1].order() {
                self.window.swap(to, to - 1);
                to -= 1;
            }
            if moved || to < at {
                self.folded = self.folded.min(to);
            }
        }
    }

    /// The belief at `now`. Ask at no earlier time later: what is older than the window is settled and forgotten.
    pub fn at(&mut self, now: Time<Push>) -> Belief {
        let mut state = match self.folded.checked_sub(1) {
            Some(last) => self.window[last].after,
            None => self.settled,
        };
        for entry in self.window.range_mut(self.folded..) {
            state = state.take(entry.placed);
            entry.after = state;
        }
        let over = now + -(WINDOW + SLACK);
        while let Some(first) = self
            .window
            .pop_front_if(|first| first.placed.when().at < over)
        {
            self.settled = first.after;
        }
        self.folded = self.window.len();

        let come = self
            .window
            .partition_point(|entry| entry.placed.when().at <= now);
        let last = match come.checked_sub(1) {
            Some(last) => self.window[last].after,
            None => self.settled,
        };
        let State {
            body: Body { cart, pole },
            lean_seen,
            sight,
            ..
        } = last.until(now);
        Belief {
            pole: lean_seen.of(pole),
            cart: sight.when().of(cart),
            sight,
        }
    }
}
