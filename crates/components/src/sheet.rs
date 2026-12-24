use clocked::{Machine, Part, Readout, Reset, Tick};
use scene::{Point, Rect, Scene, Share};
use viewtree::Attr::{AriaModal, Class, Data, Role};
use viewtree::node::{el, slot};
use viewtree::{Node, Tag, view};

use crate::catalogue::Catalogued;
use crate::disclosure::{Disclosure, Fold, Header};
use crate::gesture::{Events, Gesture};
use crate::go::Go;
use crate::inset::Inset;
use crate::layers::{Key, LayerId, Opener};
use crate::motion;
use crate::settle;
use crate::shell::Body;

/// The height of the grabber's strip at the top of the sheet, in points.
const GRABBER: f32 = 44.0;

/// How far down the sheet is pulled, as a share of its height, before letting go dismisses it.
const DISMISS_AT: f32 = 0.4;

/// The custom properties the sheet hands to the CSS (`painter.ts`): its share of openness and the keyboard's height.
const SHOWN: viewtree::Attr = Data("prop-shown");
const INSET: viewtree::Attr = Data("prop-inset");

/// What the browser's layer host reads (`web/src/prosopon/layers.ts`): the layer's name, and the `data-field` that had
/// focus before it opened, left off when that was the page.
const LAYER: viewtree::Attr = Data("layer");
const OPENER: viewtree::Attr = Data("opener");
/// The sheet's place at the foot of the window (`floor.ts`).
const FOOT: viewtree::Attr = Data("foot");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ev {
    Flip,
    /// Escape, a tap on the scrim, a tap on the grabber, or a pull past the threshold.
    Dismiss,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Out {
    Became(Fold),
    /// Focus goes back to where the sheet was opened from, when it shuts.
    Focus(Opener),
}

/// A disclosure that stands above the page, in a layer. The page keeps the `Fold` and the `Settle` of its share of
/// openness, and lends both for a draw, with the keyboard's `Inset`.
///
/// It is drawn while its fold is open or `shown` is more than nothing, so a sheet that is closing stays until it has
/// gone, and one that is opening is drawn before its motion starts. Its body is a disclosure's, so a sheet that is
/// closing has none: it slides away with its header alone.
///
/// The motion starts only after the sheet's layer is shown: a first Typst compile holds the main thread for up to
/// 0.6 s, and a motion that began at the flip would be over before the sheet was seen. The page therefore sets its
/// `Settle` to [`Sheet::motion`] at the instant its layer is first drawn (`sources.painted` tells it), not at the flip.
#[derive(Debug, Clone)]
pub struct Sheet {
    pub(crate) layer: LayerId,
    disclosure: Disclosure,
    shown: Share,
    inset: Inset,
    opener: Opener,
}

impl Sheet {
    #[must_use]
    pub fn new(
        layer: LayerId,
        header: impl Into<Header>,
        fold: Fold,
        body_id: impl Into<String>,
        shown: Share,
        inset: Inset,
        opener: Opener,
    ) -> Self {
        Self {
            layer,
            disclosure: Disclosure::new(header, fold, body_id),
            shown,
            inset,
            opener,
        }
    }

    /// What a sheet's `Settle` is told, at `at`, to go to `fold`'s share over [`motion::SHEET_MS`].
    #[must_use]
    pub fn motion(fold: Fold, at: u64) -> settle::Event {
        settle::Event::Set {
            to: match fold {
                Fold::Shut => Share::EMPTY,
                Fold::Open => Share::FULL,
            },
            at,
            over: motion::SHEET_MS,
        }
    }

    #[must_use]
    pub fn is_drawn(&self) -> bool {
        self.disclosure.fold() == Fold::Open || self.shown != Share::EMPTY
    }

    /// The scrim over the page, the grabber, and the sheet, in that order, none of it when the sheet is not drawn. A
    /// press on the header is `flip`, the caller's own message for it, and `body` fills the region of an open sheet. Its
    /// main act stays at the sheet's foot while the rest scrolls.
    #[must_use]
    pub fn drawn<M: Clone + 'static, B: Into<Body<M>>>(
        &self,
        flip: M,
        body: impl FnOnce() -> B,
    ) -> Option<Node<M>> {
        self.is_drawn().then(|| {
            let inside = || {
                let (body, act) = body().into().drawn();
                let foot = act.map(|act| view! { Div "sheet-act" [act] });
                std::iter::once(body).chain(foot).collect()
            };
            let sheet = el(Tag::Div)
                .set(Class, "sheet")
                .set(FOOT, "sheet")
                .set(Role, "dialog")
                .set(AriaModal, "true")
                .child(el(Tag::Div).set(Class, "grabber").node())
                .child(self.disclosure.drawn("", flip, inside))
                .node();
            let layer = el(Tag::Div)
                .set(Class, "sheet-layer")
                .set(LAYER, self.layer.0)
                .set(SHOWN, format!("{:.3}", self.shown.get()))
                .set(INSET, format!("{:.1}px", self.inset.get()))
                .child(el(Tag::Div).set(Class, "scrim").node())
                .child(sheet);
            match &self.opener {
                Opener::Page => layer,
                Opener::Field(name) => layer.set(OPENER, name.as_str()),
            }
            .node()
        })
    }

    /// What the page is told of an `ev`: it shuts an open sheet and sends focus back to its opener, and has nothing to
    /// say of a shut one.
    #[must_use]
    pub fn step(&self, ev: Ev) -> Vec<Out> {
        match (self.disclosure.fold(), ev) {
            (Fold::Shut, Ev::Flip) => vec![Out::Became(Fold::Open)],
            (Fold::Shut, Ev::Dismiss) => vec![],
            (Fold::Open, Ev::Flip | Ev::Dismiss) => {
                vec![Out::Became(Fold::Shut), Out::Focus(self.opener.clone())]
            }
        }
    }

    /// A sheet of the catalogue: open, over the page, with no keyboard.
    pub(crate) fn open(layer: &'static str, title: &str, body_id: &str) -> Self {
        Self::new(
            LayerId(layer),
            title,
            Fold::Open,
            body_id,
            Share::FULL,
            Inset::NONE,
            Opener::Page,
        )
    }

    /// Where the sheet stands on a `screen`, for a sheet whose panel is `height` tall when open.
    #[must_use]
    pub fn panel(&self, screen: Rect, height: f32) -> Panel {
        #[allow(clippy::cast_possible_truncation)]
        let bottom = screen.y + screen.h - self.inset.get() as f32;
        #[allow(clippy::cast_possible_truncation)]
        let top = bottom - height * self.shown.get() as f32;
        Panel {
            height,
            scrim: Rect {
                h: (top - screen.y).max(0.0),
                ..screen
            },
            grabber: Rect {
                x: screen.x,
                y: top,
                w: screen.w,
                h: GRABBER,
            },
        }
    }

    /// Adds the sheet's regions to `scene`: the scrim, then the grabber above it, each sending `Dismiss` for a tap. The
    /// scrim is the screen above the sheet, so a tap on the sheet's own face dismisses nothing, and the targets the page
    /// adds after these lie above both. Nothing is added when the sheet is not drawn.
    pub fn claim<C>(&self, screen: Rect, height: f32, scene: &mut Scene<Ev, C>) {
        if self.is_drawn() {
            let panel = self.panel(screen, height);
            scene.regions.push((panel.scrim, Ev::Dismiss));
            scene.regions.push((panel.grabber, Ev::Dismiss));
        }
    }
}

/// Where a sheet's parts are on the screen for one draw.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Panel {
    height: f32,
    pub scrim: Rect,
    pub grabber: Rect,
}

/// The pull on a sheet's grabber. A pull follows the finger down; it is never a stop part way, since letting go either
/// dismisses the sheet or leaves it for the page's `Settle` to carry back open.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Grab {
    #[default]
    Idle,
    Pulled {
        /// Points down from where the finger went down, never negative.
        by: f32,
    },
}

impl Grab {
    /// The share of openness while pulled: the sheet as far down as the finger has taken it.
    #[must_use]
    pub fn shown(self, panel: &Panel) -> Option<Share> {
        match self {
            Grab::Idle => None,
            Grab::Pulled { by } => Some(Share::clamped(f64::from(1.0 - by / panel.height))),
        }
    }
}

/// A drag that begins on the grabber is a pull; letting go past the threshold is `Dismiss`.
impl Machine for Grab {
    type Clock = Events;
    type In<'t> = (&'t Panel, Gesture);
    type Out = Option<Ev>;

    fn step(&mut self, _: Tick<Events>, (panel, gesture): (&Panel, Gesture)) -> Option<Ev> {
        match (*self, gesture) {
            (Grab::Idle, Gesture::Drag { from, to }) if panel.grabber.holds(from) => {
                *self = Grab::Pulled { by: down(from, to) };
                None
            }
            (Grab::Pulled { .. }, Gesture::Drag { from, to }) => {
                *self = Grab::Pulled { by: down(from, to) };
                None
            }
            (Grab::Pulled { by }, Gesture::Release { .. }) => {
                *self = Grab::Idle;
                (by >= DISMISS_AT * panel.height).then_some(Ev::Dismiss)
            }
            (Grab::Idle, Gesture::Drag { .. } | Gesture::Press | Gesture::Release { .. })
            | (Grab::Pulled { .. }, Gesture::Press) => None,
        }
    }
}

fn down(from: Point, to: Point) -> f32 {
    (to.y - from.y).max(0.0)
}

impl Readout for Grab {
    type Reading = Grab;
    fn reading(&self) -> Grab {
        *self
    }
}

impl Reset for Grab {
    fn reset(&mut self) {
        *self = Grab::Idle;
    }
}

/// A sheet's seat in `Layers`: Escape asks it to dismiss, and the other keys are its own and tell nothing.
#[derive(Debug, Clone, Copy, Default)]
pub struct Seat;

impl Machine for Seat {
    type Clock = Events;
    type In<'t> = ((), Key);
    type Out = Option<Ev>;

    fn step(&mut self, _: Tick<Events>, ((), key): ((), Key)) -> Option<Ev> {
        match key {
            Key::Escape => Some(Ev::Dismiss),
            Key::Tab | Key::ShiftTab => None,
        }
    }
}

impl Readout for Seat {
    type Reading = ();
    fn reading(&self) {}
}

impl Reset for Seat {
    fn reset(&mut self) {}
}

impl Part for Seat {
    type Lent<'t> = ();
    type Ev = Key;
}

/// The sheet with its main act at the foot, when it can be done and when it cannot yet.
#[must_use]
pub(crate) fn catalogue() -> Vec<Catalogued> {
    let acting = |layer, body_id, go: Result<Go<()>, String>| {
        slot(Sheet::open(layer, "New recipe", body_id).drawn((), || {
            Body::Acting(
                view! { P "para" ["Two cups of flour, one egg."] },
                "Save".into(),
                go,
            )
        }))
    };
    crate::catalogue::states(
        "sheet",
        [
            (
                "open, with its main act",
                acting("sheet-ready", "sheet-ready-body", Ok(Go::Act(()))),
            ),
            (
                "open, with a main act that cannot be done yet",
                acting(
                    "sheet-waits",
                    "sheet-waits-body",
                    Err("A recipe needs a title".to_owned()),
                ),
            ),
        ],
    )
}
