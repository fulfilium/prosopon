//! A person's hand at a line: what presses, moves and keys mean. What is drawn meanwhile is a function of the desktop at
//! the press and of where the finger is ([`Hand::pull`]), so nothing of the way there is kept.

use serde::Deserialize;
use tiles::{Act, Axis, Desktop, Divider, Drawn, Pull, Px, Rect, Size};
use ts_rs::TS;

use crate::drawing::{Rules, keyed, named};
use crate::{Answer, Dressed};

/// How far a press may go, in pixels, and still be a tap.
const SLOP: u32 = 4;

/// A place in the frame of the drawing. A finger may be outside of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

/// What a person does at a line. `on` is a `Line::key`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
#[serde(tag = "type")]
pub enum Touch {
    Down {
        on: String,
        at: Point,
    },
    Move {
        at: Point,
    },
    Up,
    /// The press was taken away.
    Lost,
    /// A key, by the name a browser gives it, with the line that has the keyboard where one has.
    Key {
        on: Option<String>,
        key: String,
    },
}

/// The press that is going on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Hand<P> {
    Idle,
    /// It has not gone further than a tap may.
    Pressing(Press<P>),
    /// It has, and the finger is `at` now.
    Dragging {
        press: Press<P>,
        at: Point,
    },
}

/// A press on a line, as it was drawn then.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Press<P> {
    line: Divider<P>,
    name: String,
    from: Point,
    on: On,
}

/// Where on the line it went down. A tap beside the handle is one that missed what it was for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum On {
    Handle,
    Beside,
}

/// What a touch did: the hand after it, and what the desktop does.
pub(crate) struct Touched<P> {
    pub hand: Hand<P>,
    pub did: Did<P>,
}

pub(crate) enum Did<P> {
    /// Not the hand's: the browser has it.
    Passes,
    /// The hand took it, and the desktop stays.
    Stays,
    Acts(Act<P>),
}

impl<P: Dressed> Hand<P> {
    /// The name of the line under it.
    pub(crate) fn holds(&self) -> Option<&str> {
        match self {
            Hand::Idle => None,
            Hand::Pressing(press) | Hand::Dragging { press, .. } => Some(&press.name),
        }
    }

    /// What the desktop would do if it let go now after a drag.
    pub(crate) fn pull(&self) -> Option<Act<P>> {
        let Hand::Dragging { press, at } = self else {
            return None;
        };
        let by = match press.line.axis {
            Axis::Across => at.x.saturating_sub(press.from.x),
            Axis::Down => at.y.saturating_sub(press.from.y),
        };
        press
            .line
            .pulled(Pull::To(Px(press.line.at.0.saturating_add_signed(by))))
    }

    /// `touch` on `desktop`, which has not changed since the press.
    pub(crate) fn touched(
        self,
        touch: &Touch,
        desktop: &Desktop<P>,
        size: Size,
        rules: &Rules,
    ) -> Touched<P> {
        let line = |on: &str| {
            let lines = tiles::picture(desktop, size, &rules.measures).lines;
            keyed(lines, desktop).find_map(|(key, line)| (key == on).then_some(line))
        };
        let (hand, did) = match (self, touch) {
            (Hand::Idle, Touch::Down { on, at }) => match line(on) {
                Some(line) => {
                    let press = Press {
                        name: named(&line.line, desktop),
                        on: On::of(&line, *at, rules.tap),
                        from: *at,
                        line,
                    };
                    (Hand::Pressing(press), Did::Stays)
                }
                None => (Hand::Idle, Did::Passes),
            },
            (Hand::Idle, Touch::Key { on, key }) => {
                let by = keyed_pull(key);
                match on.as_deref().and_then(line).zip(by) {
                    Some((line, by)) => (Hand::Idle, line.pulled(by).map_or(Did::Stays, Did::Acts)),
                    None => (Hand::Idle, Did::Passes),
                }
            }
            (Hand::Idle, Touch::Move { .. } | Touch::Up | Touch::Lost) => (Hand::Idle, Did::Passes),
            (Hand::Pressing(press), Touch::Move { at }) if press.near(*at) => {
                (Hand::Pressing(press), Did::Stays)
            }
            (Hand::Pressing(press) | Hand::Dragging { press, .. }, Touch::Move { at }) => {
                (Hand::Dragging { press, at: *at }, Did::Stays)
            }
            (Hand::Pressing(press), Touch::Up) => {
                let round = match press.on {
                    On::Handle => press.line.pulled(Pull::Round),
                    On::Beside => None,
                };
                (Hand::Idle, round.map_or(Did::Stays, Did::Acts))
            }
            (hand @ Hand::Dragging { .. }, Touch::Up) => {
                (Hand::Idle, hand.pull().map_or(Did::Stays, Did::Acts))
            }
            (Hand::Pressing(_) | Hand::Dragging { .. }, Touch::Lost) => (Hand::Idle, Did::Stays),
            (Hand::Pressing(_) | Hand::Dragging { .. }, Touch::Key { key, .. })
                if key == "Escape" =>
            {
                (Hand::Idle, Did::Stays)
            }
            // One finger at a time, and no key moves a line that a finger holds.
            (
                hand @ (Hand::Pressing(_) | Hand::Dragging { .. }),
                Touch::Down { .. } | Touch::Key { .. },
            ) => (hand, Did::Passes),
        };
        Touched { hand, did }
    }
}

impl<P> Press<P> {
    fn near(&self, at: Point) -> bool {
        let (x, y) = (at.x.abs_diff(self.from.x), at.y.abs_diff(self.from.y));
        u64::from(x).pow(2) + u64::from(y).pow(2) <= u64::from(SLOP).pow(2)
    }
}

impl On {
    /// The handle is a tap target in the middle of a line, and all of a grey bar.
    fn of<P>(line: &Divider<P>, at: Point, tap: Px) -> On {
        let Rect { x, y, w, h } = line.rect;
        let reaches = |start: Px, length: Px, at: i32| {
            let middle = i64::from(start.0) + i64::from(length.0 / 2);
            (i64::from(at) - middle).unsigned_abs() <= u64::from(tap.0 / 2)
        };
        match line.drawn {
            Drawn::Waits(_) => On::Handle,
            Drawn::Between if reaches(x, w, at.x) && reaches(y, h, at.y) => On::Handle,
            Drawn::Between => On::Beside,
        }
    }
}

/// What a key does with the line that has the keyboard.
fn keyed_pull(key: &str) -> Option<Pull> {
    match key {
        "ArrowLeft" | "ArrowUp" => Some(Pull::Back),
        "ArrowRight" | "ArrowDown" => Some(Pull::On),
        "Home" => Some(Pull::Start),
        "End" => Some(Pull::End),
        _ => None,
    }
}

impl<P> Did<P> {
    /// The answer to the host, with `step` for the act.
    pub(crate) fn answer(self, step: impl FnOnce(Act<P>) -> Option<crate::Step>) -> Answer {
        match self {
            Did::Passes => Answer::Passes,
            Did::Stays => Answer::Draws,
            Did::Acts(act) => step(act).map_or(Answer::Draws, |step| Answer::Steps { step }),
        }
    }
}
