use viewtree::Attr::{self, AriaLabel, Class};
use viewtree::gap::{Mark, STILL_TRYING, TRY_AGAIN};
use viewtree::kit::{button, para};
use viewtree::node::{el, text};
use viewtree::{Node, Tag, view};

use crate::catalogue::Catalogued;
use crate::go::Go;

/// One item of a list: a title, a line of facts, and what can be done with it. [`Item::draw`] draws it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item<A> {
    title: String,
    facts: String,
    opens: Option<Go<A>>,
    press: Option<(String, A)>,
}

/// An item of a list: a title and its facts, which [`Item::opens`] and [`Item::press`] can make tappable.
///
/// ```
/// use components::{Go, item};
/// use viewtree::gap::Mark;
/// let recipe = item("Pear porridge", "15 min").opens(Go::Act("show"));
/// let task = item("Water the plants", "Open").press("Done", "take");
/// let drawn = task.draw(Mark::Quiet);
/// ```
#[must_use]
pub fn item<A>(title: impl Into<String>, facts: impl Into<String>) -> Item<A> {
    Item {
        title: title.into(),
        facts: facts.into(),
        opens: None,
        press: None,
    }
}

impl<A: Clone + 'static> Item<A> {
    /// A tap anywhere on the item does `go`; a reader hears one button or link named by the title.
    #[must_use]
    pub fn opens(mut self, go: Go<A>) -> Self {
        self.opens = Some(go);
        self
    }

    /// A second button, saying `label`, that sends `act`; a tap on it does not open the item.
    #[must_use]
    pub fn press(mut self, label: impl Into<String>, act: A) -> Self {
        self.press = Some((label.into(), act));
        self
    }

    /// The item under `mark`: its own words while quiet, "still trying" in the facts' place when a write has gone on
    /// past ten seconds, and the store's words (clipped to one line, whole in the label) when it refused, with the
    /// press trying again by the same act.
    #[must_use]
    pub fn draw(self, mark: Mark<'_>) -> Node<A> {
        let facts = |words: &str| para("item-facts", words);
        let (class, facts, again) = match mark {
            Mark::Quiet => ("item", facts(&self.facts), None),
            Mark::StillTrying => ("item", facts(STILL_TRYING), None),
            Mark::Refused { words } => (
                "item refused",
                view! { P {Class => "item-facts clipped", AriaLabel => words} [words] },
                Some(TRY_AGAIN),
            ),
        };
        let title = match self.opens {
            None => para("item-title", self.title.as_str()),
            go @ Some(_) => Go::tap(
                go,
                "item-title item-open tap",
                vec![text(self.title)],
                |e, _| e,
            ),
        };
        let press = self.press.map(|(label, act)| {
            let label = again.map_or(label, str::to_owned);
            (
                "press".to_owned(),
                button("item-press tap", label.as_str(), act),
            )
        });
        let parts = [("title".to_owned(), title), ("facts".to_owned(), facts)];
        el(Tag::Li)
            .set(Attr::Class, class)
            .keyed(parts.into_iter().chain(press))
            .node()
    }
}

/// An item in each of its states.
#[must_use]
pub(crate) fn catalogue() -> Vec<Catalogued> {
    let facts = || item::<()>("Pear porridge", "15 min · Breakfast · Quick");
    let open = || facts().opens(Go::Act(()));
    let refused = Mark::Refused {
        words: "The store kept the older copy, which someone else changed first.",
    };
    let drawn = |item: Item<()>, mark| view! { Ul "pile" [item.draw(mark)] };
    crate::catalogue::states(
        "item",
        [
            ("plain", drawn(item("Rhubarb fool", ""), Mark::Quiet)),
            ("with facts", drawn(facts(), Mark::Quiet)),
            ("opens", drawn(open(), Mark::Quiet)),
            (
                "with a press",
                drawn(facts().press("Done", ()), Mark::Quiet),
            ),
            (
                "opens and has a press",
                drawn(open().press("Done", ()), Mark::Quiet),
            ),
            (
                "still trying",
                drawn(open().press("Done", ()), Mark::StillTrying),
            ),
            ("refused", drawn(open().press("Done", ()), refused)),
            (
                "a long title that wraps",
                drawn(
                    item(
                        "Lemon and chickpea traybake with charred greens and a herb dressing",
                        "40 min · Dinner",
                    )
                    .opens(Go::Act(()))
                    .press("Done", ()),
                    Mark::Quiet,
                ),
            ),
        ],
    )
}
