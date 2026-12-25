use clocked::{Machine, Part, Readout, Reset, Tick};
use partnames::Attr::{AriaModal, Class, Data, Role};
use partnames::node::{el, slot};
use partnames::{Node, Tag, view};

use crate::catalogue::Catalogued;
use crate::disclosure::{Disclosure, Fold};
use crate::events::Events;
use crate::go::Go;
use crate::inset::Inset;
use crate::label::Shows;
use crate::layers::{Key, LayerId, Opener};
use crate::shell::Body;

/// The custom property the sheet hands to the CSS (`painter.ts`): the keyboard's height.
const INSET: partnames::Attr = Data("prop-inset");

/// What the browser's layer host reads (`web/src/prosopon/layers.ts`): the layer's name, and the `data-field` that had
/// focus before it opened, left off when that was the page.
const LAYER: partnames::Attr = Data("layer");
const OPENER: partnames::Attr = Data("opener");
/// The sheet's place at the foot of the window (`floor.ts`).
const FOOT: partnames::Attr = Data("foot");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ev {
    Flip,
    /// Escape, a tap on the scrim or the grabber, or a pull on the grabber.
    Dismiss,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Out {
    Became(Fold),
    /// Focus goes back to where the sheet was opened from, when it shuts.
    Focus(Opener),
}

/// A disclosure that stands above the page, in a layer. The page keeps the `Fold` and lends it for a draw, with the
/// keyboard's `Inset`.
///
/// It is drawn while its fold is open. How it moves is not the page's: the browser lets a sheet that is drawn enter, and
/// keeps the picture of one that is gone until it has left (`web/src/prosopon/leaving.ts`).
#[derive(Debug, Clone)]
pub struct Sheet {
    pub(crate) layer: LayerId,
    disclosure: Disclosure,
    inset: Inset,
    opener: Opener,
}

impl Sheet {
    #[must_use]
    pub fn new(
        layer: LayerId,
        header: impl Into<Shows>,
        fold: Fold,
        body_id: impl Into<String>,
        inset: Inset,
        opener: Opener,
    ) -> Self {
        Self {
            layer,
            disclosure: Disclosure::new(header, fold, body_id),
            inset,
            opener,
        }
    }

    /// The scrim over the page, the grabber, and the sheet, in that order, none of it when the sheet is shut. A
    /// press on the header is `flip`, the caller's own message for it, and `body` fills the region of an open sheet. Its
    /// main act stays at the sheet's foot while the rest scrolls.
    #[must_use]
    pub fn drawn<M: Clone + 'static, B: Into<Body<M>>>(
        &self,
        flip: M,
        body: impl FnOnce() -> B,
    ) -> Option<Node<M>> {
        (self.disclosure.fold() == Fold::Open).then(|| {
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
            Inset::NONE,
            Opener::Page,
        )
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
                crate::sentence(crate::Telling::Read, "Two cups of flour, one egg."),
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
