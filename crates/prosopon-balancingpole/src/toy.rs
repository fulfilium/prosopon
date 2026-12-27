//! The whole toy: the world, the four parts on their clocks, and the ways between them, played from a schedule.

use std::num::NonZeroUsize;

use clocked::{Fixed, Machine, Periodic, Runner, Tick};
use scene::Time;

use crate::link::{Air, Weather, link};
use crate::parts::{Camera, Level, Push, Pusher, Told, chooser};
use crate::reading::{Age, Reading, Turn};
use crate::world::{Body, Finger, Motor, Truth, World};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Who {
    Angle,
    Picture,
    Chooser,
    Push,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Trouble {
    Way(Weather),
    /// Its clock runs so many millionths fast.
    Drift(i16),
    /// It misses so many turns.
    Miss(u16),
}

/// What happens at one millisecond of a schedule. A schedule is a `clocked::Timed<Move>`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Move {
    Finger(Finger),
    To(Who, Trouble),
}

/// The most by which a clock may drift, in millionths. [`crate::reading::DRIFT`] is what two such clocks may differ by, and
/// a little more.
pub const FASTEST: i16 = 1000;

/// No part is owed more turns than this in one millisecond.
const MOST: NonZeroUsize = NonZeroUsize::new(4).unwrap();

const MILLISECOND: u64 = 1_000_000;

/// One millisecond, as each part finds it.
pub(crate) struct Now<'a> {
    pub(crate) tick: Tick<Truth>,
    pub(crate) moves: &'a [Move],
    pub(crate) world: &'a mut World,
    pub(crate) said: &'a mut Reading<Push, Told>,
}

pub(crate) type Part = Box<dyn FnMut(&mut Now<'_>)>;

/// A machine that hears something of the world, and whose way carries what it makes to another clock.
pub(crate) fn part<M, B>(
    who: Who,
    machine: M,
    hears: impl for<'w> Fn(&'w World) -> M::In<'w> + 'static,
    air: Air<M::Clock, B, M::Out>,
) -> Part
where
    M: Machine<Clock: Periodic + Copy + Default, Out: Copy> + 'static,
    B: 'static,
{
    acting(who, machine, hears, air, |_, _, _| ())
}

/// A [`part`] that does something in the world too, at each turn that it does not miss.
pub(crate) fn acting<M, B>(
    who: Who,
    mut machine: M,
    hears: impl for<'w> Fn(&'w World) -> M::In<'w> + 'static,
    mut air: Air<M::Clock, B, M::Out>,
    acts: impl Fn(&mut Now<'_>, Tick<M::Clock>, M::Out) + 'static,
) -> Part
where
    M: Machine<Clock: Periodic + Copy + Default, Out: Copy> + 'static,
    B: 'static,
{
    let mut clock = Fixed::new(Runner::new(M::Clock::default()), MOST);
    let mut miss = 0_u16;
    // A `Fixed` gives a tick when it is over. One whole tick is over at the start, so the first turn is at time zero.
    let mut elapsed = 1_000_000_000_u64.div_ceil(u64::from(M::Clock::RATE));
    let mut fast = 0_i16;
    Box::new(move |now| {
        for &happens in now.moves {
            match happens {
                Move::To(to, trouble) if to == who => match trouble {
                    Trouble::Way(weather) => air.turn(weather),
                    Trouble::Drift(millionths) => fast = millionths,
                    Trouble::Miss(turns) => miss = turns,
                },
                Move::To(..) | Move::Finger(_) => {}
            }
        }
        for turn in clock.advance(elapsed).ticks {
            let made = if miss > 0 {
                miss -= 1;
                Turn::Missed
            } else {
                let made = machine.step(turn, hears(now.world));
                acts(now, turn, made);
                Turn::Done(made)
            };
            air.send(now.tick, turn, made);
        }
        elapsed = MILLISECOND.saturating_add_signed(i64::from(fast));
        air.pass(now.tick);
    })
}

/// One life of the pole, from how it was put on the rail. For the next life, make another.
pub struct Toy {
    world: World,
    said: Reading<Push, Told>,
    parts: [Part; 4],
}

/// What is true now, and what the push last said.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shown {
    pub world: World,
    pub said: Reading<Push, Told>,
}

impl Toy {
    #[must_use]
    pub fn new(body: Body) -> Self {
        let (lean, hears_lean) = link(4, 1);
        let (place, hears_place) = link(100, 1);
        let (word, hears_word) = link(10, 1);
        let (told, hears_told) = link(10, 25);
        let pusher = Pusher::new(body, hears_lean, hears_place, hears_word);
        Self {
            world: World::new(body),
            said: Reading::new(
                Time::ZERO,
                Told {
                    motor: Motor::Brake,
                    thinks: Age::Fresh(body),
                    seen: Reading::new(Time::ZERO, ()).when(),
                    sight: Reading::new(Time::ZERO, body.cart.place),
                },
            ),
            parts: [
                part(Who::Angle, Level, |world| &world.body, lean),
                part(Who::Picture, Camera, |world| &world.body, place),
                part(Who::Chooser, chooser(hears_told), |_| (), word),
                acting(Who::Push, pusher, World::motor, told, |now, turn, told| {
                    now.world.tell(told.motor);
                    *now.said = Reading::new(Time::of(turn), told);
                }),
            ],
        }
    }

    #[must_use]
    pub const fn shown(&self) -> Shown {
        Shown {
            world: self.world,
            said: self.said,
        }
    }
}

impl Machine for Toy {
    type Clock = Truth;
    type In<'t> = &'t [Move];
    type Out = Shown;

    fn step(&mut self, tick: Tick<Truth>, moves: &[Move]) -> Shown {
        for &happens in moves {
            match happens {
                Move::Finger(finger) => self.world.finger = finger,
                Move::To(..) => {}
            }
        }
        for part in &mut self.parts {
            part(&mut Now {
                tick,
                moves,
                world: &mut self.world,
                said: &mut self.said,
            });
        }
        self.world = self.world.after();
        self.shown()
    }
}
