use clocked::{Circuit, Events, Part, Readout, Reset, Tick};
use partnames::Attr::{AriaModal, Class, Data, Role};
use partnames::node::{el, slot};
use partnames::{Node, Tag, view};

use crate::catalogue::Catalogued;
use crate::disclosure::{Disclosure, Fold};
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
/// A sheet's place at the foot of the window (`floor.ts`).
const FOOT: partnames::Attr = Data("foot");
/// Which edge a sheet stands at, when it is not the foot (`components.css`, `layers.ts`).
const EDGE: partnames::Attr = Data("edge");

/// The edge of the window a sheet stands at. It enters from there and leaves to there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Edge {
    /// Over the whole window, bars included, and on the keyboard, whose height is the `Inset`. In a wide window it is a
    /// box in the middle.
    Foot(Inset),
    /// Under what stays at the head (`data-head`) and above what stays at the foot (`data-foot`), so both stay free to
    /// press.
    Head,
}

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

/// A disclosure in a layer over the page.
///
/// It stands at one `Edge` of the window. The page keeps the `Fold` and lends it for a draw, and the sheet is drawn
/// while its fold is open. How it moves is not the page's: the browser lets a sheet that is drawn enter, and
/// keeps the picture of one that is gone until it has left (`web/src/prosopon/leaving.ts`).
#[derive(Debug, Clone)]
pub struct Sheet {
    layer: LayerId,
    disclosure: Disclosure,
    edge: Edge,
    opener: Opener,
}

impl Sheet {
    #[must_use]
    pub fn new(
        layer: LayerId,
        header: impl Into<Shows>,
        fold: Fold,
        body_id: impl Into<String>,
        edge: Edge,
        opener: Opener,
    ) -> Self {
        Self {
            layer,
            disclosure: Disclosure::new(header, fold, body_id),
            edge,
            opener,
        }
    }

    /// The scrim and the sheet, while it is open.
    ///
    /// The sheet has a grabber when it stands at the foot. A press on the header is `flip`, the caller's own message for it, and `body` fills the region of an open sheet. Its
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
            let title_and_body = self.disclosure.drawn("", flip, inside);
            let sheet = el(Tag::Div).set(Class, "sheet").set(Role, "dialog");
            let layer = el(Tag::Div)
                .set(Class, "sheet-layer")
                .set(LAYER, self.layer.0);
            let scrim = el(Tag::Div).set(Class, "scrim").node();
            let layer = match self.edge {
                Edge::Foot(inset) => layer
                    .set(INSET, format!("{:.1}px", inset.get()))
                    .child(scrim)
                    .child(
                        sheet
                            .set(FOOT, "sheet")
                            .set(AriaModal, "true")
                            .child(el(Tag::Div).set(Class, "grabber").node())
                            .child(title_and_body)
                            .node(),
                    ),
                Edge::Head => layer
                    .set(EDGE, "head")
                    .child(scrim)
                    .child(sheet.child(title_and_body).node()),
            };
            match &self.opener {
                Opener::Page => layer,
                Opener::Field(name) => layer.set(OPENER, name.as_str()),
            }
            .node()
        })
    }

    /// What the page is told of an `ev`.
    ///
    /// It shuts an open sheet and sends focus back to its opener, and has nothing to say of a shut one.
    #[must_use]
    #[doc(hidden)]
    pub fn step(&self, ev: Ev) -> Vec<Out> {
        match (self.disclosure.fold(), ev) {
            (Fold::Shut, Ev::Flip) => vec![Out::Became(Fold::Open)],
            (Fold::Shut, Ev::Dismiss) => vec![],
            (Fold::Open, Ev::Flip | Ev::Dismiss) => {
                vec![Out::Became(Fold::Shut), Out::Focus(self.opener.clone())]
            }
        }
    }

    /// The id of its body, which ids inside the body start with.
    pub(crate) fn body_id(&self) -> &str {
        self.disclosure.body_id()
    }

    /// A sheet of the catalogue: open, over the page, in the one layer that the catalogue's sheets at its edge share.
    pub(crate) fn open(body_id: &str, title: &str, edge: Edge) -> Self {
        let layer = match edge {
            Edge::Foot(_) => "sheet",
            Edge::Head => "panel",
        };
        Self::new(
            LayerId(layer),
            title,
            Fold::Open,
            body_id,
            edge,
            Opener::Page,
        )
    }
}

/// A sheet's seat in `Layers`: Escape asks it to dismiss, and the other keys are its own and tell nothing.
#[derive(Debug, Clone, Copy, Default)]
pub struct Seat;

impl Circuit for Seat {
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

/// The sheet at each edge, with its main act at its end, when it can be done and when it cannot yet.
#[must_use]
pub(crate) fn catalogue() -> Vec<Catalogued> {
    let acting = |body_id, edge, go: Result<Go<()>, String>| {
        slot(Sheet::open(body_id, "New recipe", edge).drawn((), || {
            Body::Acting(
                crate::sentence(crate::Telling::Read, "Two cups of flour, one egg."),
                "Save".into(),
                go,
            )
        }))
    };
    let ready = || Ok(Go::Act(()));
    let waits = || Err("A recipe needs a title".to_owned());
    let foot = Edge::Foot(Inset::NONE);
    crate::catalogue::states(
        "sheet",
        [
            (
                "open, with its main act",
                acting("sheet-ready-body", foot, ready()),
            ),
            (
                "open, with a main act that cannot be done yet",
                acting("sheet-waits-body", foot, waits()),
            ),
            (
                "open at the head, with its main act",
                acting("sheet-head-ready-body", Edge::Head, ready()),
            ),
            (
                "open at the head, with a main act that cannot be done yet",
                acting("sheet-head-waits-body", Edge::Head, waits()),
            ),
        ],
    )
}
