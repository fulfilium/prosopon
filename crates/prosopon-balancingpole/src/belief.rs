//! What the toy believes: the fold of the readings of the last second, in the order in which they were made, from the state
//! that those before them left. A [`Log`] holds it. In which order they came is no part of it, once the log has caught up.

use std::cmp::Ordering;

use clocked::log::{Behind, Log, Now};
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
/// So many readings are folded in one turn of the push, late ones and those that a pair of times moved among them.
///
/// While a way stays late, `d / t + 2a` are wanted, where a late reading comes each `t` turns, `d` readings are after it, and
/// `a` readings come in a turn. When each lean is a second late, that is `1030 / 5 + 2.5`, and late pictures add to it. When
/// a way gets quicker, late leans of two kinds come at once for a while. Then the log is behind for longer, and catches up.
const STEPS: usize = 256;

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
    /// What the newest of the pictures that the belief rests on showed: where the cart was.
    pub sight: Reading<Push, f64>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum What {
    Did(Motor),
    Lean(f64),
    Place(f64),
}

/// Where a reading stands among the others: by its time, and at one time the motor, the lean, the place. No part makes two
/// readings at one time.
#[derive(Clone, Copy, Debug)]
struct Key(Time<Push>, u8);

impl Ord for Key {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.0 - Time::ZERO)
            .total_cmp(&(other.0 - Time::ZERO))
            .then(self.1.cmp(&other.1))
    }
}

impl PartialOrd for Key {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for Key {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other).is_eq()
    }
}

impl Eq for Key {}

/// A reading, and what it says on the clock of the push.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Heard {
    seen: Seen,
    placed: Reading<Push, What>,
}

#[derive(Clone, Copy, Debug)]
struct State {
    at: Time<Push>,
    body: Body,
    motor: Motor,
    told: Time<Push>,
    lean_seen: Moment<Push>,
    sight: Reading<Push, f64>,
}

impl State {
    fn until(mut self, to: Time<Push>) -> Self {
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

    fn take(self, placed: Reading<Push, What>) -> Self {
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
struct Maps {
    angle: ClockMap<Angle, Push>,
    picture: ClockMap<Picture, Push>,
}

impl Maps {
    fn place(&self, seen: Seen) -> Reading<Push, What> {
        match seen {
            Seen::Did(motor) => motor.map(What::Did),
            Seen::Lean(lean) => lean.on(&self.angle).map(What::Lean),
            Seen::Place(place) => place.on(&self.picture).map(What::Place),
        }
    }

    fn hear(&self, seen: Seen) -> (Key, Heard) {
        let kind = match seen {
            Seen::Did(_) => 0,
            Seen::Lean(_) => 1,
            Seen::Place(_) => 2,
        };
        let placed = self.place(seen);
        (Key(placed.when().at, kind), Heard { seen, placed })
    }
}

/// Every reading before this is settled at `now`.
fn over(now: Time<Push>) -> Key {
    Key(now + -(WINDOW + SLACK), 0)
}

/// Once its log has caught up, the belief is a function of two sets, the pairs of times and the readings, and it hears each
/// member once. A pair has to come before the readings that it places are settled. It takes out a reading that it moves to
/// before a settled one. A clock from which no pair came for twenty seconds is known so badly that the next pair may move a
/// reading by more than [`SLACK`]. In both cases the order counts.
pub struct Estimate {
    maps: Maps,
    log: Log<Key, Heard, State>,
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
            log: Log::new(
                State {
                    at: start.at,
                    body,
                    motor: Motor::Brake,
                    told: start.at,
                    lean_seen: start,
                    sight: start.of(body.cart.place),
                },
                over(start.at),
                ROOM,
                |state, heard| state.take(heard.placed),
            ),
            refused: 0,
        }
    }

    /// Take a reading into the set, or refuse it when it is older than the window.
    pub fn hear(&mut self, now: Time<Push>, seen: Seen) {
        let (key, heard) = self.maps.hear(seen);
        let taken = match heard.placed.within(now, WINDOW) {
            Age::Fresh(_) => self.log.insert(key, heard).is_ok(),
            Age::TooOld => false,
        };
        self.refused += u64::from(!taken);
    }

    /// How many readings came when their second was over, or were refused by the log when they came or when a pair moved them.
    #[must_use]
    pub const fn refused(&self) -> u64 {
        self.refused
    }

    /// Take a pair of times into its set. It may move each reading that came over that clock, so all are placed again.
    pub fn know(&mut self, met: Met) {
        match met {
            Met::Angle(pair) => self.maps.angle.meet(pair),
            Met::Picture(pair) => self.maps.picture.meet(pair),
        }
        self.refused += self.log.moved(|heard| self.maps.hear(heard.seen)) as u64;
    }

    /// The belief at `now`. Ask at no earlier time later: what is older than the window is settled and forgotten.
    ///
    /// It folds at most [`STEPS`] readings. While some are left, the belief is without those that came late, and rests on where
    /// the others were placed before.
    pub fn at(&mut self, now: Time<Push>) -> Belief {
        self.log.advance(STEPS);
        self.log.settle(over(now));
        let last = match self.log.at(&Key(now, u8::MAX)) {
            Now::Whole(state) => state,
            Now::Behind(Behind { was, .. }) => was,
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

#[cfg(test)]
mod tests {
    use super::*;

    fn at<C: clocked::Clock>(ms: u32) -> Time<C> {
        Time::ZERO + f64::from(ms) / 1000.0
    }

    /// Each lean and each picture comes 980 ms late, the motor is told at every turn, and both clocks tell their times.
    #[test]
    fn the_steps_are_enough_when_everything_stays_late() {
        let mut estimate = Estimate::new(Body::default());
        for ms in 0..5000 {
            let now = at(ms);
            let from = now + -0.002;
            let motor = Motor::Push(f64::from(ms % 7));
            estimate.hear(now, Seen::Did(Reading::new(now, motor)));
            if let Some(made) = ms.checked_sub(980) {
                if made % 5 == 0 {
                    estimate.hear(now, Seen::Lean(Reading::new(at(made), 0.01)));
                }
                if made % 33 == 0 {
                    estimate.hear(now, Seen::Place(Reading::new(at(made), 0.01)));
                }
            }
            if ms % 125 == 0 {
                let there = at(ms);
                estimate.know(Met::Angle(Pair {
                    there,
                    from,
                    to: now,
                }));
            }
            if ms % 99 == 0 {
                let there = at(ms);
                estimate.know(Met::Picture(Pair {
                    there,
                    from,
                    to: now,
                }));
            }
            estimate.at(now);
            if let Now::Behind(Behind { taken, .. }) = estimate.log.at(&Key(now, u8::MAX)) {
                assert!(taken <= 2 * ROOM, "at {ms} ms, after {taken} steps");
            }
        }
    }
}
