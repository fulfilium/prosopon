//! The toy at the pace of a screen: one life of the pole after another, a finger on the glass, and the picture.

use std::convert::Infallible;
use std::f64::consts::TAU;
use std::num::NonZeroUsize;

use clocked::{Circuit, Fixed, Runner};
use scene::{Affine, Item, Rect, Scene};
use viewtree::node::Never;

use crate::link::Weather;
use crate::page::Late;
use crate::reading::Age;
use crate::toy::{Move, Shown, Toy, Trouble, Who};
use crate::world::{Body, FINGER, Finger, LENGTH, RAIL, Truth};

/// A frame that comes later than this many milliseconds after the last one makes up no more than them.
const MOST: NonZeroUsize = NonZeroUsize::new(100).unwrap();

/// How many milliseconds a pole that fell lies there.
const LIES: u32 = 2000;

/// What goes wrong on the page while nobody asks for it: in each so many milliseconds, at that one of them.
const TROUBLES: [(u64, u64, Who, Trouble); 7] = [
    (u64::MAX, 0, Who::Angle, Trouble::Drift(38)),
    (u64::MAX, 0, Who::Picture, Trouble::Drift(-100)),
    (u64::MAX, 0, Who::Push, Trouble::Drift(62)),
    // One picture is overtaken by the next three.
    (900, 400, Who::Picture, Trouble::Way(Weather::Hold(120))),
    (1300, 700, Who::Picture, Trouble::Way(Weather::Lose(2))),
    (1100, 900, Who::Push, Trouble::Miss(5)),
    (3000, 1500, Who::Chooser, Trouble::Miss(2)),
];

/// The troubles that the page sets in its millisecond `ms`.
pub fn troubles(ms: u64) -> impl Iterator<Item = Move> {
    TROUBLES
        .iter()
        .filter(move |&&(every, at, ..)| ms % every == at)
        .map(|&(_, _, who, trouble)| Move::To(who, trouble))
}

/// The picture shows a thing however old it is: that is what it is for.
const ANY: f64 = f64::INFINITY;

/// The colours of the picture, each `0xrrggbbaa`.
#[derive(Clone, Copy, Debug)]
pub struct Inks {
    pub rail: u32,
    pub sight: u32,
    pub thought: u32,
    pub truth: u32,
}

/// Where the metres of the world are in a box of the page.
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    unit: f64,
    /// The middle of the rail, at the height of the pivot.
    middle: (f64, f64),
}

/// Metres above and below the pivot, and to each side of the middle. On a phone, about half of a
/// pole that lies at the end of the rail is seen.
const ABOVE: f64 = LENGTH + 0.15;
const BELOW: f64 = 0.2;
const ASIDE: f64 = RAIL + 0.45;
/// The rail is so much longer than the cart's way, since the cart is wide.
const END: f64 = RAIL + 0.2;

impl Frame {
    #[must_use]
    pub fn of(wide: f64, high: f64) -> Self {
        let unit = (wide / (2.0 * ASIDE)).min(high / (ABOVE + BELOW));
        let spare = high - unit * (ABOVE + BELOW);
        Self {
            unit,
            middle: (wide / 2.0, spare / 2.0 + unit * ABOVE),
        }
    }

    /// The point of the page as metres from the middle of the rail to the right, and up from the pivot.
    fn metres(self, x: f64, y: f64) -> (f64, f64) {
        (
            (x - self.middle.0) / self.unit,
            (self.middle.1 - y) / self.unit,
        )
    }

    #[expect(clippy::cast_possible_truncation, reason = "a screen's numbers")]
    fn affine(self) -> Affine {
        let unit = self.unit as f32;
        Affine::scale(unit, unit).then(Affine::translate(
            self.middle.0 as f32,
            self.middle.1 as f32,
        ))
    }
}

/// One life of the pole.
struct Life {
    toy: Toy,
    clock: Fixed<Truth>,
    /// What happens at its next millisecond.
    moves: Vec<Move>,
    finger: Finger,
    /// Milliseconds since it fell.
    lain: u32,
}

impl Life {
    /// The pole stands in the middle, and the finger that is on the glass is where it is.
    fn new(late: Late, finger: Finger) -> Self {
        let body = Body::default();
        let finger = finger.again(&body);
        Self {
            toy: Toy::new(body),
            clock: Fixed::new(Runner::new(Truth), MOST),
            moves: vec![comes(late), Move::Finger(finger)],
            finger,
            lain: 0,
        }
    }

    fn put(&mut self, finger: Finger) {
        self.finger = finger;
        self.moves.push(Move::Finger(finger));
    }

    fn pass(&mut self, nanoseconds: u64) {
        for tick in self.clock.advance(nanoseconds).ticks {
            self.moves.extend(troubles(tick.n()));
            let shown = self.toy.step(tick, &self.moves);
            self.moves.clear();
            if shown.world.body.lies() {
                self.lain += 1;
            }
        }
    }
}

const fn comes(late: Late) -> Move {
    Move::To(Who::Picture, Trouble::Way(Weather::Late(late.ms())))
}

/// The toy as the page plays it.
pub struct Play {
    life: Life,
    late: Late,
    /// The time up to which it is played, in milliseconds.
    played: f64,
}

impl Play {
    #[must_use]
    pub fn new(now: f64) -> Self {
        Self {
            life: Life::new(Late::Little, Finger::Away),
            late: Late::Little,
            played: now,
        }
    }

    /// From now on the picture comes so late.
    pub fn choose(&mut self, late: Late) {
        if late != self.late {
            self.life.moves.push(comes(late));
            self.late = late;
        }
    }

    /// The time goes on to `now`. A frame has the time at which it began, and a finger may have moved after that.
    pub fn pass(&mut self, now: f64) {
        if self.life.lain > LIES {
            self.life = Life::new(self.late, self.life.finger);
        }
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a time that goes back is none"
        )]
        self.life.pass(((now - self.played) * 1e6) as u64);
        self.played = self.played.max(now);
    }

    /// A finger comes down at `now` on a point of a picture that is so wide and so high.
    pub fn press(&mut self, now: f64, x: f64, y: f64, wide: f64, high: f64) {
        self.pass(now);
        let (across, up) = Frame::of(wide, high).metres(x, y);
        let finger = Finger::press(&self.life.toy.shown().world.body, across, up);
        self.life.put(finger);
    }

    pub fn slide(&mut self, now: f64, x: f64, y: f64, wide: f64, high: f64) {
        self.pass(now);
        let (across, up) = Frame::of(wide, high).metres(x, y);
        self.life.put(self.life.finger.slide(across, up));
    }

    pub fn lift(&mut self, now: f64) {
        self.pass(now);
        self.life.put(Finger::Away);
    }

    /// What the page says of the pole when it does not stand.
    #[must_use]
    pub fn says(&self) -> &'static str {
        if self.life.toy.shown().world.body.lies() {
            "It fell. It will stand again in a moment."
        } else {
            ""
        }
    }

    #[must_use]
    pub fn picture(&self, wide: f64, high: f64, inks: Inks) -> Scene<Never, Infallible> {
        picture(&self.life.toy.shown(), Frame::of(wide, high), inks)
    }
}

/// The last picture of the cart, then what the toy believes, then what is true. What it believes is drawn wider, so it shows
/// round the truth where the two agree. A toy that has lost the lean believes nothing.
#[expect(clippy::cast_possible_truncation, reason = "a screen's numbers")]
fn picture(shown: &Shown, frame: Frame, inks: Inks) -> Scene<Never, Infallible> {
    let place = frame.affine();
    let bar = |to: Affine, (x, y, w, h): (f64, f64, f64, f64), round: f64, rgba| Item::Fill {
        to: to.then(place),
        rect: Rect {
            x: x as f32,
            y: y as f32,
            w: w as f32,
            h: h as f32,
        },
        round: round as f32,
        rgba,
    };
    let at = |across: f64, up: f64| Affine::translate(across as f32, -up as f32);
    let cart = |across, wider: f64, rgba| {
        let (w, h) = (0.3 + 2.0 * wider, 0.12 + 2.0 * wider);
        bar(
            at(across, 0.0),
            (-w / 2.0, -0.03 - wider, w, h),
            0.03 + wider,
            rgba,
        )
    };
    let pair = |body: Body, wider: f64, rgba| {
        let w = 0.05 + 2.0 * wider;
        let to = Affine::turn((body.pole.lean / TAU) as f32).then(at(body.cart.place, 0.0));
        [
            cart(body.cart.place, wider, rgba),
            bar(
                to,
                (-w / 2.0, -LENGTH - wider, w, LENGTH + wider),
                w / 2.0,
                rgba,
            ),
        ]
    };
    let mut scene = Scene::with_capacity(7, 0);
    scene.items.push(bar(
        at(0.0, 0.0),
        (-END, 0.09, 2.0 * END, 0.015),
        0.0,
        inks.rail,
    ));
    if let Age::Fresh(told) = shown.said.within(shown.said.when().at, ANY) {
        if let Age::Fresh(sight) = told.sight.within(told.sight.when().at, ANY) {
            scene.items.push(cart(sight, 0.0, inks.sight));
        }
        if let Age::Fresh(thought) = told.thinks {
            scene.items.extend(pair(thought, 0.035, inks.thought));
        }
    }
    scene.items.extend(pair(shown.world.body, 0.0, inks.truth));
    match shown.world.finger {
        Finger::Away => {}
        Finger::At { across, up, .. } => scene.items.push(bar(
            at(across, up),
            (-FINGER, -FINGER, 2.0 * FINGER, 2.0 * FINGER),
            FINGER,
            inks.sight,
        )),
    }
    scene
}

#[cfg(target_arch = "wasm32")]
mod browser {
    use wasm_bindgen::JsError;
    use wasm_bindgen::prelude::wasm_bindgen;

    use super::Inks;

    #[wasm_bindgen]
    pub struct Play(super::Play);

    #[wasm_bindgen]
    impl Play {
        #[wasm_bindgen(constructor)]
        #[must_use]
        pub fn new(now: f64) -> Self {
            Self(super::Play::new(now))
        }

        /// The picture's fills at `now`, as `canvas.parts` takes them. `late` is what the view says of the picture.
        ///
        /// # Errors
        /// `late` is no lateness that the page offers.
        #[expect(clippy::too_many_arguments, reason = "numbers for the browser")]
        pub fn draw(
            &mut self,
            late: &str,
            now: f64,
            wide: f64,
            high: f64,
            rail: u32,
            sight: u32,
            thought: u32,
            truth: u32,
        ) -> Result<Vec<u32>, JsError> {
            let late = late.parse().map_err(|e: String| JsError::new(&e))?;
            self.0.choose(late);
            self.0.pass(now);
            let inks = Inks {
                rail,
                sight,
                thought,
                truth,
            };
            Ok(self.0.picture(wide, high, inks).fills())
        }

        pub fn press(&mut self, now: f64, x: f64, y: f64, wide: f64, high: f64) {
            self.0.press(now, x, y, wide, high);
        }

        pub fn slide(&mut self, now: f64, x: f64, y: f64, wide: f64, high: f64) {
            self.0.slide(now, x, y, wide, high);
        }

        pub fn lift(&mut self, now: f64) {
            self.0.lift(now);
        }

        #[must_use]
        pub fn says(&self) -> String {
            self.0.says().to_owned()
        }
    }
}
