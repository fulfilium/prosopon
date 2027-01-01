//! The Dial page: a ring of marks and a hand that goes round it, a picture that this module draws at each frame of the
//! screen. The page shows it three times: for show with the marks the person chooses, as a clock with a mark a second,
//! and with the hand at rest, which reads no time and so is drawn again only when what it is made from changes. The
//! page's script gives it the time and the colours of the look (`web/src/example/main.ts`), and
//! `web/src/prosopon/canvas.ts` puts the fills on the page.

use std::convert::Infallible;
use std::str::FromStr;

use components::{Back, Go, button, column, label, page as shell, row};
use scene::{Affine, Item, Rect, Scene};
use viewtree::node::{Never, foreign};
use viewtree::{Node, Program, view};

/// How many marks stand round the dial, from one to [`Marks::MOST`]. Its text is what the picture is drawn from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Marks(u8);

impl Marks {
    const ONE: Marks = Marks(1);
    const MOST: u8 = 12;

    fn more(self) -> Option<Marks> {
        (self.0 < Marks::MOST).then_some(Marks(self.0 + 1))
    }

    fn words(self) -> String {
        match self.0 {
            1 => "1 mark".to_owned(),
            n => format!("{n} marks"),
        }
    }
}

impl FromStr for Marks {
    type Err = String;

    fn from_str(text: &str) -> Result<Marks, String> {
        text.parse()
            .ok()
            .filter(|n| (1..=Marks::MOST).contains(n))
            .map(Marks)
            .ok_or_else(|| format!("{text} is no count of marks from 1 to {}", Marks::MOST))
    }
}

/// The colours the dial is drawn in, each `0xrrggbbaa`.
#[derive(Debug, Clone, Copy)]
pub struct Inks {
    pub mark: u32,
    pub hand: u32,
}

/// How long the hand takes to go round.
const ROUND: f64 = 12.0;

/// The dial at `seconds`, as wide as the shorter side of its box and in the middle of it. The hand goes round once in
/// [`ROUND`] seconds, and a mark is the longer the nearer the hand is to it.
#[must_use]
pub fn dial(
    marks: Marks,
    seconds: f64,
    wide: f32,
    high: f32,
    inks: Inks,
) -> Scene<Never, Infallible> {
    let unit = wide.min(high) / 200.0;
    let place = Affine::scale(unit, unit).then(Affine::translate(wide / 2.0, high / 2.0));
    #[expect(clippy::cast_possible_truncation, reason = "a part of one turn")]
    let hand = (seconds / ROUND).fract() as f32;
    // A bar that stands out from the middle, `turns` round from the top.
    let bar = |turns: f32, from: f32, to: f32, broad: f32, rgba| Item::Fill {
        to: Affine::turn(turns).then(place),
        rect: Rect {
            x: -broad / 2.0,
            y: -to,
            w: broad,
            h: to - from,
        },
        round: broad / 2.0,
        rgba,
    };
    let mut scene = Scene::with_capacity(usize::from(marks.0) + 1, 0);
    scene.items.extend((0..marks.0).map(|n| {
        let turns = f32::from(n) / f32::from(marks.0);
        // Half a turn away is 1, and at the mark is 0.
        let away = 2.0 * ((turns - hand + 0.5).rem_euclid(1.0) - 0.5).abs();
        let near = (1.0 - 4.0 * away).max(0.0);
        bar(turns, 72.0, 80.0 + 16.0 * near, 6.0, inks.mark)
    }));
    scene.items.push(bar(hand, -8.0, 60.0, 4.0, inks.hand));
    scene
}

#[derive(Debug, Clone, Copy)]
pub enum Msg {
    To(Marks),
}

pub struct Dial;

impl Program for Dial {
    type Model = Marks;
    type Msg = Msg;
    type Effect = Never;
    type Flags = ();
    type Slot = Never;
    type Sub = Never;

    fn init((): ()) -> (Marks, Vec<Never>) {
        (Marks(3), Vec::new())
    }

    fn update(marks: &mut Marks, Msg::To(next): Msg) -> Vec<Never> {
        *marks = next;
        Vec::new()
    }

    fn view(marks: &Marks) -> Node<Msg> {
        let (says, next) = match marks.more() {
            Some(more) => ("Add a mark", more),
            None => ("Start again with one", Marks::ONE),
        };
        let dial = |name: &'static str, marks: Marks, says: &str| {
            column([
                (
                    "dial",
                    view! { Div "dial" [foreign(name, name, marks.0.to_string())] },
                ),
                ("says", label(says)),
            ])
        };
        shell(
            "Dial",
            Back::Nowhere,
            column([
                (
                    "dials",
                    row([
                        ("dial", dial("dial", *marks, "For show")),
                        (
                            "clock",
                            dial("clock", Marks(Marks::MOST), "A clock"),
                        ),
                        ("rest", dial("rest", *marks, "At rest")),
                    ]),
                ),
                ("marks", label(marks.words())),
                ("next", button(says, Go::Act(Msg::To(next)))),
            ]),
        )
    }
}

impl viewtree::host::Silent for Dial {}

#[cfg(target_arch = "wasm32")]
mod browser {
    use wasm_bindgen::JsError;
    use wasm_bindgen::prelude::wasm_bindgen;

    use super::{Inks, Marks};

    /// The dial's fills, as `canvas.parts` takes them. `marks` is what the view says of the picture.
    #[wasm_bindgen]
    pub fn dial(
        marks: &str,
        seconds: f64,
        wide: f32,
        high: f32,
        mark: u32,
        hand: u32,
    ) -> Result<Vec<u32>, JsError> {
        let marks: Marks = marks.parse().map_err(|e: String| JsError::new(&e))?;
        Ok(super::dial(marks, seconds, wide, high, Inks { mark, hand }).fills())
    }
}
