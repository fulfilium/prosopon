use viewtree::Attr;
use viewtree::gap::Mark;
use viewtree::kit::{button, para};
use viewtree::node::{el, text};
use viewtree::{Node, Tag};

use crate::catalogue::Catalogued;
use crate::go::Go;
use crate::layout::rows;
use crate::title::Title;

/// One item of a list: a title over its facts, and what can be done with it. [`Item::draw`] draws it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item<A> {
    title: Title,
    opens: Option<Go<A>>,
    press: Option<(String, A)>,
}

/// An item of a list: a [`Title`], which [`Item::opens`] and [`Item::press`] can make tappable.
///
/// ```
/// use components::{Go, Title, item, rows};
/// use viewtree::gap::Mark;
/// let recipe = item(Title::new("Pear porridge").facts(["15 min", "Breakfast"])).opens(Go::Act("show"));
/// let task = item("Water the plants").press("Done", "take");
/// let both = rows([("pears", recipe.draw(Mark::Quiet)), ("plants", task.draw(Mark::Quiet))]);
/// ```
#[must_use]
pub fn item<A>(title: impl Into<Title>) -> Item<A> {
    Item {
        title: title.into(),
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

    /// Drawn under `mark`, as [`Title::under`] says it; the press keeps its label.
    #[must_use]
    pub fn draw(self, mark: Mark<'_>) -> Node<A> {
        let title = self.title.under(mark);
        let facts = title.line();
        let title = match self.opens {
            None => para("item-title", title.words),
            go @ Some(_) => Go::tap(
                go,
                "item-title item-open tap",
                vec![text(title.words)],
                |e, _| e,
            ),
        };
        let press = self.press.map(|(label, act)| {
            (
                "press".to_owned(),
                button("button item-press tap", label.as_str(), act),
            )
        });
        let parts = [("title".to_owned(), title), ("facts".to_owned(), facts)];
        el(Tag::Div)
            .set(Attr::Class, "item")
            .named(parts.into_iter().chain(press))
            .node()
    }
}

/// An item in each of its states.
#[must_use]
pub(crate) fn catalogue() -> Vec<Catalogued> {
    let facts = || item::<()>(Title::new("Pear porridge").facts(["15 min", "Breakfast", "Quick"]));
    let open = || facts().opens(Go::Act(()));
    let refused = Mark::Refused {
        words: "The store kept the older copy, which someone else changed first.",
    };
    let drawn = |item: Item<()>, mark| rows([("item", item.draw(mark))]);
    crate::catalogue::states(
        "item",
        [
            ("plain", drawn(item("Rhubarb fool"), Mark::Quiet)),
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
                        Title::new(
                            "Lemon and chickpea traybake with charred greens and a herb dressing",
                        )
                        .facts(["40 min", "Dinner"]),
                    )
                    .opens(Go::Act(()))
                    .press("Done", ()),
                    Mark::Quiet,
                ),
            ),
        ],
    )
}
