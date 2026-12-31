//! The gallery: the component library's catalogue drawn on one page, each entry headed by its piece and its state.
//! That page takes no input and asks nothing of its host, so its acts, effects and slots are all `Never`. The page of
//! [`Sheets`] opens the catalogue's sheets over itself, as a person meets them.
#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::num::NonZeroU8;

use components::catalogue::{self, Catalogued};
use components::layers::LayerId;
use components::stack::{Named, Stack};
use components::{
    Back, Bar, Body, Field, Fold, Go, Keyboard, Matter, News, Shell, Topline, Typed, Unkeyed,
    Write, button, column, label, row,
};
use serde::{Deserialize, Serialize};
use viewtree::node::{El, Never, Tag, el, text};
use viewtree::replica::Network;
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

/// The layers of the page: the panel of its bar, one for the catalogue's sheets at the head of the window, one for
/// those at the foot, which can stand over the other two, and one for the sheet of keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Pane {
    News,
    Panel,
    Sheet,
    Keys,
}

impl Named for Pane {
    const ALL: &'static [Pane] = &[Pane::News, Pane::Panel, Pane::Sheet, Pane::Keys];

    fn id(self) -> LayerId {
        LayerId(match self {
            Pane::News => "news",
            Pane::Panel => "panel",
            Pane::Sheet => "sheet",
            Pane::Keys => return Keyboard::LAYER,
        })
    }
}

/// The stack the page's layers keep.
pub type Panes = Stack<Pane, 4>;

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
/// the foot cover its field. Its bar takes each thing that it can hold, and its panel opens another page.
pub struct Sheets;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Place {
    #[default]
    Sheets,
    Grace,
}

/// What the bar can change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Part {
    Way,
    Tabs,
    News,
    Act,
}

impl Part {
    const ALL: [Part; 4] = [Part::Way, Part::Tabs, Part::News, Part::Act];

    fn turns(self) -> &'static str {
        match self {
            Part::Way => "Change the way back",
            Part::Tabs => "Change the tabs",
            Part::News => "Change what is said",
            Part::Act => "Change the act",
        }
    }
}

/// What the page shows: what is open in each layer, by its number among the sheets of that layer, how often each part of
/// the bar was changed, and what the field holds.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Shown {
    place: Place,
    open: BTreeMap<Pane, usize>,
    turned: BTreeMap<Part, usize>,
    words: String,
}

impl Shown {
    fn turned<T: Copy, const N: usize>(&self, part: Part, states: [T; N]) -> Option<T> {
        let turned = self.turned.get(&part).copied().unwrap_or(0);
        states.get(turned % (N + 1)).copied()
    }

    fn ends(&self) -> Bar<Msg> {
        let back = match self.turned(Part::Way, ["Everything Ada wrote in the spring", "Talks"]) {
            None => Back::Nowhere,
            Some(words) => Back::To(words.into(), Go::Act(Msg::Open(Place::Sheets))),
        };
        match self.turned(Part::Act, ["More"]) {
            None => back.into(),
            Some(words) => back.beside(words, Go::Act(Msg::Turn(Part::Act))),
        }
    }

    fn topline(&self) -> Topline<Msg> {
        let said = [
            ["3 letters were not sent", "3 not sent", "3"],
            [
                "The letter to Grace was not sent",
                "1 letter was not sent",
                "1 not sent",
            ],
        ];
        let news = match self.turned(Part::News, said) {
            None => News::Quiet("Nothing needs you".to_owned()),
            Some([longest, shorter @ ..]) => News::Said {
                matter: Matter::Failed,
                network: Network::Online,
                longest: longest.to_owned(),
                shorter: shorter.map(str::to_owned).into(),
                aside: None,
            },
        };
        let fold = Fold::of_open(self.open.contains_key(&Pane::News));
        let line = Topline::new(Pane::News.id(), news, fold, Msg::Flip(Pane::News, 0));
        match self.turned(Part::Tabs, ["Talks"]) {
            Some(words) => {
                let tab =
                    |words: &'static str| (words, button(words, Go::Act(Msg::Open(Place::Sheets))));
                line.with_tabs(row([tab(words), tab("People")]))
            }
            None => line,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Msg {
    /// Opens this sheet of the layer, or shuts what the layer holds.
    Flip(Pane, usize),
    Turn(Part),
    /// Opens a page, and shuts the panel that led to it.
    Open(Place),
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
            Msg::Turn(part) => *shown.turned.entry(part).or_default() += 1,
            Msg::Open(place) => {
                shown.place = place;
                shown.open.remove(&Pane::News);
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
        let turns = Part::ALL.map(|part| {
            let words = part.turns();
            (words.to_owned(), button(words, Go::Act(Msg::Turn(part))))
        });
        let (place, shell) = match shown.place {
            Place::Sheets => {
                let body = Body::Writing(column(openers.chain(turns).chain(rows)), send);
                ("sheets", Shell::new("Sheets", shown.ends(), body))
            }
            Place::Grace => ("grace", Shell::new("Grace", shown.ends(), column(rows))),
        };
        let inside = || {
            column([
                ("words", label("What was not sent is listed here.")),
                (
                    "grace",
                    button("Open Grace", Go::Act(Msg::Open(Place::Grace))),
                ),
            ])
        };
        let sheets = shown.open.iter().filter_map(|(&pane, &nth)| {
            let entry = of(pane).nth(nth)?;
            Some(entry.node.map(move |()| Msg::Flip(pane, nth)))
        });
        el(Tag::Div)
            .child(shown.topline().over(place, shell, inside))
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
viewtree::export_circuit!(GallerySheets = Panes);
