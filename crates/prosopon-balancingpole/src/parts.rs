//! The four parts, each on its own clock. The angle and the picture say nothing of time. The chooser and the push say how
//! old a value they take. None of them says how late, lost or badly timed the messages are.

use clocked::{Circuit, Clock, Periodic, Pipe, Tick};
use clocked_derive::Part;
use scene::Time;

use crate::belief::{Belief, Estimate, Met, Seen};
use crate::link::{Ear, Newest};
use crate::reading::{Age, Moment, Reading, Turn};
use crate::world::{Body, Motor, Pole};

/// Two hundred times a second: how far the pole leans.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Angle;
impl Clock for Angle {}
impl Periodic for Angle {
    const RATE: u32 = 200;
}

pub struct Level;
impl Circuit for Level {
    type Clock = Angle;
    type In<'t> = &'t Body;
    type Out = f64;
    fn step(&mut self, _: Tick<Angle>, body: &Body) -> f64 {
        body.pole.lean
    }
}

/// Thirty times a second: where the cart is, to half a centimetre.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Picture;
impl Clock for Picture {}
impl Periodic for Picture {
    const RATE: u32 = 30;
}

pub struct Camera;
impl Circuit for Camera {
    type Clock = Picture;
    type In<'t> = &'t Body;
    type Out = f64;
    fn step(&mut self, _: Tick<Picture>, body: &Body) -> f64 {
        (body.cart.place * 200.0).round() / 200.0
    }
}

/// Four times a second: where the cart should be.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Choice;
impl Clock for Choice {}
impl Periodic for Choice {
    const RATE: u32 = 4;
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Word {
    /// Go to this place on the rail.
    Go(f64),
    Stay,
}

/// A step towards the middle, from where the push believes the cart to be.
pub struct Chooser;
impl Circuit for Chooser {
    type Clock = Choice;
    type In<'t> = Reading<Choice, Turn<Told>>;
    type Out = Word;
    fn step(&mut self, turn: Tick<Choice>, told: Self::In<'_>) -> Word {
        match told.within(Time::of(turn), 0.5) {
            Age::Fresh(Turn::Done(Told {
                thinks: Age::Fresh(Body { cart, .. }),
                ..
            })) => Word::Go(cart.place - cart.place.clamp(-0.3, 0.3)),
            Age::Fresh(
                Turn::Done(Told {
                    thinks: Age::TooOld,
                    ..
                })
                | Turn::Missed,
            )
            | Age::TooOld => Word::Stay,
        }
    }
}

/// The chooser with what it hears of the push.
#[must_use]
pub const fn chooser(told: Ear<Push, Choice, Told>) -> Pipe<Newest<Push, Choice, Told>, Chooser> {
    Pipe(Newest::new(told), Chooser)
}

/// A thousand times a second: what the motor should do.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Push;
impl Clock for Push {}
impl Periodic for Push {
    const RATE: u32 = 1000;
}

/// What the push says at each of its turns.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Told {
    pub motor: Motor,
    /// The pole and the cart as it believes them to be, when it knows enough to push.
    pub thinks: Age<Body>,
    /// When the pole's lean was last seen.
    pub seen: Moment<Push>,
    /// Where the cart was in the last picture.
    pub sight: Reading<Push, f64>,
}

/// It hears the lean, the place and what the motor was told at the last turn, and keeps the belief.
pub struct Mind {
    /// When it had its last turn, once it has had one.
    turned: Option<Time<Push>>,
    lean: Ear<Angle, Push, f64>,
    place: Ear<Picture, Push, f64>,
    estimate: Estimate,
}

impl Circuit for Mind {
    type Clock = Push;
    type In<'t> = Motor;
    type Out = Belief;

    fn step(&mut self, turn: Tick<Push>, did: Motor) -> Belief {
        let now = Time::of(turn);
        if let Some(pair) = self.lean.look(turn) {
            self.estimate.know(Met::Angle(pair));
        }
        if let Some(pair) = self.place.look(turn) {
            self.estimate.know(Met::Picture(pair));
        }
        if let Some(then) = self.turned.replace(now) {
            self.estimate.hear(now, Seen::Did(Reading::new(then, did)));
        }
        while let Some(lean) = self.lean.next(turn) {
            if let Some(lean) = lean.done() {
                self.estimate.hear(now, Seen::Lean(lean));
            }
        }
        while let Some(place) = self.place.next(turn) {
            if let Some(place) = place.done() {
                self.estimate.hear(now, Seen::Place(place));
            }
        }
        self.estimate.at(now)
    }
}

/// The lean may be this old. The pole falls faster than that is safe with more.
pub const LEAN_WITHIN: f64 = 0.05;
/// The cart is where the motor took it, so its sighting may be old.
const PLACE_WITHIN: f64 = 2.0;
/// The chooser speaks four times a second, so this is two turns and some lateness.
const WORD_WITHIN: f64 = 0.6;
/// Past this lean no push brings the pole back.
const LOST: f64 = 0.9;
const STRONGEST: f64 = 20.0;

/// If it knows the lean and the place, it pushes. If not, it brakes.
pub struct Steer;
impl Circuit for Steer {
    type Clock = Push;
    type In<'t> = (Belief, Reading<Push, Turn<Word>>);
    type Out = Told;

    fn step(&mut self, turn: Tick<Push>, (belief, word): Self::In<'_>) -> Told {
        let now = Time::of(turn);
        let seen = belief.pole.when();
        let sight = belief.sight;
        match (
            belief.pole.within(now, LEAN_WITHIN),
            belief.cart.within(now, PLACE_WITHIN),
        ) {
            (Age::Fresh(pole), Age::Fresh(cart)) => {
                let away = match word.within(now, WORD_WITHIN) {
                    Age::Fresh(Turn::Done(Word::Go(place))) => cart.place - place,
                    Age::Fresh(Turn::Done(Word::Stay) | Turn::Missed) | Age::TooOld => 0.0,
                };
                Told {
                    motor: if pole.lean.abs() < LOST {
                        Motor::Push(hold_up(pole, away, cart.speed))
                    } else {
                        Motor::Brake
                    },
                    thinks: Age::Fresh(Body { cart, pole }),
                    seen,
                    sight,
                }
            }
            (Age::TooOld, _) | (Age::Fresh(_), Age::TooOld) => Told {
                motor: Motor::Brake,
                thinks: Age::TooOld,
                seen,
                sight,
            },
        }
    }
}

/// The weights that cost least for this pole and cart, when a metre away, a metre a second and a lean are weighed against
/// the push that they take (a linear quadratic regulator).
fn hold_up(pole: Pole, away: f64, speed: f64) -> f64 {
    (8.86 * away + 10.58 * speed + 58.87 * pole.lean + 14.88 * pole.spin)
        .clamp(-STRONGEST, STRONGEST)
}

/// It hears what the motor was last told.
#[derive(Part)]
#[part(clock = Push, every_tick, input(did: Motor), out = |steer| -> Told { steer })]
pub struct Pusher {
    #[part(from(did))]
    mind: Mind,
    #[part(from())]
    word: Newest<Choice, Push, Word>,
    #[part(from(mind, word))]
    steer: Steer,
}

impl Pusher {
    /// `body` is how the pole was put there.
    #[must_use]
    pub fn new(
        body: Body,
        lean: Ear<Angle, Push, f64>,
        place: Ear<Picture, Push, f64>,
        word: Ear<Choice, Push, Word>,
    ) -> Self {
        Self {
            mind: Mind {
                turned: None,
                lean,
                place,
                estimate: Estimate::new(body),
            },
            word: Newest::new(word),
            steer: Steer,
        }
    }
}
