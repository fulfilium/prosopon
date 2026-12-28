//! The belief of the pole on the sketch of the piece. It has the names of `src/belief.rs`, so that the parts and the toy
//! are compiled a second time on it. What it does while it is behind is chosen for each run.

use std::cell::{Cell, RefCell};
use std::cmp::Ordering;
use std::time::Instant;

use scene::Time;

use crate::log::{Behind, Log, Now, Refused};
use crate::parts::Push;
use crate::reading::{Age, ClockMap, Moment, Reading};
pub use crate::today::{Belief, Met, Seen, WINDOW};
use crate::today::{Maps, State, What};
use crate::world::{Body, Motor};

const SLACK: f64 = 0.05;
const ROOM: usize = 1600;

/// What the pole acts on while its log is behind.
#[derive(Clone, Copy, Debug)]
pub enum Acts {
    /// The state that has the newest and passes over what came late.
    Was,
    /// The state that is right, moved on from its own time to now.
    Right,
    /// Nothing, so it brakes.
    Not,
}

/// One turn of the push.
#[derive(Clone, Copy, Debug, Default)]
pub struct Turn {
    pub steps: usize,
    /// So many states were made wrong by a lean, by a picture or a record of the motor, and by a pair of times.
    pub leans: usize,
    pub others: usize,
    pub met: usize,
    pub left: usize,
    pub held: usize,
    pub refused: usize,
    /// Nanoseconds in all, and for the pairs of times alone.
    pub took: u64,
    pub knew: u64,
}

thread_local! {
    pub static RUN: Cell<(usize, Acts)> = const { Cell::new((256, Acts::Was)) };
    pub static TURNS: RefCell<Vec<Turn>> = const { RefCell::new(Vec::new()) };
}

/// The time, then the motor before the lean before the place. A time has no order of its own, since a number may be none.
#[derive(Clone, Copy, PartialEq)]
struct Key(Time<Push>, u8);

impl Eq for Key {}
impl PartialOrd for Key {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Key {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.0 - Time::ZERO)
            .total_cmp(&(other.0 - Time::ZERO))
            .then(self.1.cmp(&other.1))
    }
}

#[derive(Clone, Copy, PartialEq)]
struct Heard {
    seen: Seen,
    placed: Reading<Push, What>,
}

pub struct Estimate {
    maps: Maps,
    log: Log<Key, Heard, State>,
    refused: u64,
    turn: Turn,
}

fn step(state: State, _: &Key, heard: &Heard) -> State {
    state.take(heard.placed)
}

fn place(maps: &Maps, seen: Seen) -> (Key, Heard) {
    let placed = maps.place(seen);
    let kind = match seen {
        Seen::Did(_) => 0,
        Seen::Lean(_) => 1,
        Seen::Place(_) => 2,
    };
    (Key(placed.when().at, kind), Heard { seen, placed })
}

fn nanos(since: Instant) -> u64 {
    u64::try_from(since.elapsed().as_nanos()).unwrap_or(u64::MAX)
}

impl Estimate {
    pub fn new(body: Body) -> Self {
        let start = Moment {
            at: Time::ZERO,
            off: 0.0,
        };
        let state = State {
            at: start.at,
            body,
            motor: Motor::Brake,
            told: start.at,
            lean_seen: start,
            sight: start.of(body.cart.place),
        };
        Self {
            maps: Maps {
                angle: ClockMap::together(),
                picture: ClockMap::together(),
            },
            log: Log::new(state, Key(start.at + -1.0, 0), ROOM, step),
            refused: 0,
            turn: Turn::default(),
        }
    }

    pub const fn slot() -> usize {
        Log::<Key, Heard, State>::SLOT
    }

    pub fn hear(&mut self, now: Time<Push>, seen: Seen) {
        let start = Instant::now();
        let left = self.log.left();
        let (key, heard) = place(&self.maps, seen);
        let done = match heard.placed.within(now, WINDOW) {
            Age::Fresh(_) => self.log.insert(key, heard),
            Age::TooOld => Err(Refused::Settled),
        };
        match done {
            Ok(()) => {
                // The reading itself is one of those left.
                let wrong = self.log.left() - left - 1;
                match seen {
                    Seen::Lean(_) => self.turn.leans += wrong,
                    Seen::Did(_) | Seen::Place(_) => self.turn.others += wrong,
                }
            }
            Err(Refused::Full | Refused::Settled) => {
                self.refused += 1;
                self.turn.refused += 1;
            }
        }
        self.turn.took += nanos(start);
    }

    #[allow(dead_code, reason = "the laws alone ask for it")]
    pub const fn refused(&self) -> u64 {
        self.refused
    }

    pub fn know(&mut self, met: Met) {
        let start = Instant::now();
        let left = self.log.left();
        match met {
            Met::Angle(pair) => self.maps.angle.meet(pair),
            Met::Picture(pair) => self.maps.picture.meet(pair),
        }
        let maps = &self.maps;
        self.log.moved(|heard| place(maps, heard.seen));
        self.turn.met += self.log.left() - left;
        self.turn.knew += nanos(start);
        self.turn.took += nanos(start);
    }

    pub fn at(&mut self, now: Time<Push>) -> Belief {
        let (most, acts) = RUN.get();
        let start = Instant::now();
        self.turn.steps = self.log.advance(most);
        self.log.settle(Key(now + -(WINDOW + SLACK), 0));
        let state = match self.log.at(&Key(now, u8::MAX)) {
            Now::Whole(state) => state.until(now),
            Now::Behind(Behind { was, right, left }) => {
                self.turn.left = left;
                match acts {
                    Acts::Was => was.until(now),
                    Acts::Right => right.until(now),
                    Acts::Not => State {
                        lean_seen: Moment {
                            at: now + -WINDOW,
                            off: 0.0,
                        },
                        ..was.until(now)
                    },
                }
            }
        };
        self.turn.held = self.log.len();
        self.turn.took += nanos(start);
        let turn = std::mem::take(&mut self.turn);
        TURNS.with_borrow_mut(|turns| {
            // A run that nobody measures makes no room, and so nothing is allocated.
            if turns.len() < turns.capacity() {
                turns.push(turn);
            }
        });
        Belief {
            pole: state.lean_seen.of(state.body.pole),
            cart: state.sight.when().of(state.body.cart),
            sight: state.sight,
        }
    }
}
