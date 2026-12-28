//! The gallery: the component library's catalogue drawn on one page, each entry headed by its piece and its state.
//! That page takes no input and asks nothing of its host, so its acts, effects and slots are all `Never`. The page of
//! [`Sheets`] opens the catalogue's sheets over itself, as a person meets them.
#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::num::NonZeroU8;

use components::catalogue::{self, Catalogued};
use components::layers::LayerId;
use components::stack::{Named, Stack};
use components::{Back, Body, Field, Go, Typed, Unkeyed, Write, button, column, label, page};
use serde::{Deserialize, Serialize};
use viewtree::node::{El, Never, Tag, el, text};
use viewtree::{Attr, Node, Program};

/// The page, as the host drives it.
pub struct Gallery;

/// One entry: its piece and state as a heading, then the piece drawn in a frame that the page knows by the piece.
fn entry(piece: &str, state: &str, drawn: Node<()>) -> Node<()> {
    el(Tag::Section)
        .set(Attr::Class, "example")
        .child(el(Tag::H2).child(text(format!("{piece}: {state}"))).node())
        .child(
            el(Tag::Div)
                .set(Attr::Class, format!("frame {piece}"))
                .child(drawn)
                .node(),
        )
        .node()
}

/// The host draws a notice's box (`toast.ts`), so no piece does: these hold it still, its words and its one press.
fn toasts(page: El<()>) -> El<()> {
    let toast = |words: &str| {
        partnames::view! { Div "toast" [
            text(words.to_owned()),
            partnames::view! { Button { Attr::Type => "button" } [text("Undo".to_owned())] },
        ] }
    };
    page.child(entry("toast", "one line", toast("Deleted.")))
        .child(entry(
            "toast",
            "two lines",
            toast("This is too long for one message. Send it in parts."),
        ))
}

impl Program for Gallery {
    type Model = ();
    type Msg = ();
    type Effect = Never;
    type Flags = ();
    type Slot = Never;
    type Sub = Never;

    fn init((): ()) -> ((), Vec<Never>) {
        ((), Vec::new())
    }

    fn update((): &mut (), (): ()) -> Vec<Never> {
        Vec::new()
    }

    fn view((): &()) -> Node<()> {
        let page = catalogue::all().into_iter().fold(el(Tag::Div), |page, c| {
            page.child(entry(c.piece, c.state, c.node))
        });
        toasts(page).node()
    }
}

impl viewtree::host::Silent for Gallery {}

/// The layers of the catalogue's sheets: one at the head of the window and one at the foot, which can stand over it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Pane {
    Panel,
    Sheet,
}

impl Named for Pane {
    const ALL: &'static [Pane] = &[Pane::Panel, Pane::Sheet];

    fn id(self) -> LayerId {
        LayerId(match self {
            Pane::Panel => "panel",
            Pane::Sheet => "sheet",
        })
    }
}

/// The stack the page's layers keep.
pub type Panes = Stack<Pane, 2>;

/// Every entry of the catalogue that is a sheet, with the layer it is drawn in.
fn sheets() -> impl Iterator<Item = (Pane, Catalogued)> {
    catalogue::all().into_iter().filter_map(|entry| {
        let mut layer = None;
        entry.node.elements(&mut |_, e| {
            let named = |pane: &Pane| {
                e.attrs
                    .iter()
                    .any(|(attr, name)| *attr == Attr::Data("layer") && name == pane.id().0)
            };
            layer = layer.or(Pane::ALL.iter().copied().find(named));
        });
        layer.map(|pane| (pane, entry))
    })
}

/// A page to write on that opens each sheet of the catalogue: the ones at the head hang under its bar, and the ones at
/// the foot cover its field.
pub struct Sheets;

/// What is open in each layer, by its number among the sheets of that layer, and what the field holds.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Shown {
    open: BTreeMap<Pane, usize>,
    words: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Msg {
    /// Opens this sheet of the layer, or shuts what the layer holds.
    Flip(Pane, usize),
    Wrote(String),
}

impl Program for Sheets {
    type Model = Shown;
    type Msg = Msg;
    type Effect = Never;
    type Flags = ();
    type Slot = Never;
    type Sub = Never;

    fn init((): ()) -> (Shown, Vec<Never>) {
        (Shown::default(), Vec::new())
    }

    fn update(shown: &mut Shown, msg: Msg) -> Vec<Never> {
        match msg {
            Msg::Flip(pane, nth) => {
                if shown.open.remove(&pane).is_none() {
                    shown.open.insert(pane, nth);
                }
            }
            Msg::Wrote(words) => shown.words = words,
        }
        Vec::new()
    }

    fn view(shown: &Shown) -> Node<Msg> {
        let lines = Unkeyed::Lines {
            most: NonZeroU8::MIN.saturating_add(5),
        };
        let field = Field::new("words", "Write to Ada", lines, shown.words.as_str());
        let send = Write::new(
            &field,
            |Typed(words)| Msg::Wrote(words),
            "Send",
            Ok(Go::Act(Msg::Flip(Pane::Sheet, 0))),
        );
        let openers = Pane::ALL.iter().flat_map(|pane| {
            of(*pane).enumerate().map(|(nth, entry)| {
                let name = format!("{}: {}", entry.piece, entry.state);
                (name.clone(), button(name, Go::Act(Msg::Flip(*pane, nth))))
            })
        });
        let rows = (1..=ROWS).map(|n| (format!("row {n}"), label(format!("Recipe {n}"))));
        let sheets = shown.open.iter().filter_map(|(&pane, &nth)| {
            let entry = of(pane).nth(nth)?;
            Some(entry.node.map(move |()| Msg::Flip(pane, nth)))
        });
        el(Tag::Div)
            .child(page(
                "Sheets",
                Back::Nowhere.beside("Panel", Go::Act(Msg::Flip(Pane::Panel, 0))),
                Body::Writing(column(openers.chain(rows)), send),
            ))
            .child(sheets.collect::<Vec<_>>())
            .node()
    }
}

/// The sheets of one layer, in the catalogue's order.
fn of(pane: Pane) -> impl Iterator<Item = Catalogued> {
    sheets().filter_map(move |(at, entry)| (at == pane).then_some(entry))
}

/// Enough rows for the page to scroll in every window.
const ROWS: usize = 40;

impl viewtree::host::Silent for Sheets {}

#[cfg(target_arch = "wasm32")]
viewtree::export_element!(GalleryPage = Gallery);

#[cfg(target_arch = "wasm32")]
viewtree::export_element!(SheetsPage = Sheets);

#[cfg(target_arch = "wasm32")]
viewtree::export_machine!(GallerySheets = Panes);
