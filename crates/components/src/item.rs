use partnames::Attr;
use partnames::gap::Mark;
use partnames::kit::Reading;
use partnames::node::{el, text};
use partnames::{Moment, Node, Tag, view};

use crate::Share;
use crate::catalogue::Catalogued;
use crate::go::Go;
use crate::layout::rows;
use crate::scale::{Places, Sign};
use crate::sentence::{Sentence, link};
use crate::title::Title;

/// One item of a list.
///
/// A title over its facts, and what can be done with it. [`Item::draw`] draws it.
#[derive(Debug, Clone, PartialEq)]
pub struct Item<A> {
    title: Title,
    measure: Option<(String, Places)>,
    opens: Opens<A>,
    press: Option<(String, Press<A>)>,
}

/// What a tap on the item does, and whether what it opens is on the screen now.
#[derive(Debug, Clone, PartialEq)]
enum Opens<A> {
    Nothing,
    Another(Go<A>),
    Current(Go<A>),
}

#[derive(Debug, Clone, PartialEq)]
enum Press<A> {
    Sends(A),
    Spent,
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
        measure: None,
        opens: Opens::Nothing,
        press: None,
    }
}

impl<A: Clone + 'static> Item<A> {
    /// The item's number, and its picture.
    ///
    /// Its value in words, and a picture of it on a scale from none to all. A [`Share`] is a bar, and
    /// [`Places`] says what a share that is not there leaves. The scales of a list's rows are equally long, so their bars
    /// can be compared.
    ///
    /// ```
    /// use components::{Places, Share, Sign, item, rows};
    /// use viewtree::gap::Mark;
    /// let share = Share::clamped;
    /// let shares = [("Ada", "62%", share(0.62)), ("Grace", "38%", share(0.38))];
    /// let compared = rows(shares.map(|(name, words, share)| {
    ///     (name, item::<()>(name).measured(words, share).draw(Mark::Quiet))
    /// }));
    /// let held = Places::from(share(0.62)).with(Sign::Short, share(0.8));
    /// let short = item::<()>("Ada").measured("62%", held);
    /// ```
    #[must_use]
    pub fn measured(mut self, value: impl Into<String>, places: impl Into<Places>) -> Self {
        self.measure = Some((value.into(), places.into()));
        self
    }

    /// A tap anywhere does `go`.
    ///
    /// A reader hears one button or link named by the title.
    #[must_use]
    pub fn opens(mut self, go: Go<A>) -> Self {
        self.opens = Opens::Another(go);
        self
    }

    /// `opens`, for the open row. That is the row whose thing is on the screen beside the list. It has the ground and
    /// the edge of a chosen option, and a reader hears that it is the current one (`aria-current`).
    ///
    /// ```
    /// use components::{Go, Item, item};
    /// let open = "pears";
    /// let row = |name: &'static str| {
    ///     let row: Item<&str> = item(name);
    ///     if name == open { row.current(Go::Act(name)) } else { row.opens(Go::Act(name)) }
    /// };
    /// ```
    #[must_use]
    pub fn current(mut self, go: Go<A>) -> Self {
        self.opens = Opens::Current(go);
        self
    }

    /// A second button, which sends `act`.
    ///
    /// It says `label`, and a tap on it does not open the item. A screen reader says the label and then the title, as
    /// "Cancel, Pear porridge", so that the buttons of a list's rows are told apart.
    #[must_use]
    pub fn press(mut self, label: impl Into<String>, act: A) -> Self {
        self.press = Some((label.into(), Press::Sends(act)));
        self
    }

    /// The press once it has nothing left to send. Given the label the press had, its room stays, so nothing in the list
    /// moves. It is not seen, tapped, focused or read aloud, and a tap there opens an item that [`Item::opens`].
    #[must_use]
    pub fn spent(mut self, label: impl Into<String>) -> Self {
        self.press = Some((label.into(), Press::Spent));
        self
    }

    /// Drawn under `mark`, as [`Title::under`] says it; the press keeps its label.
    #[must_use]
    pub fn draw(self, mark: Mark<'_>) -> Node<A> {
        let title = self.title.under(mark);
        let facts = title.line();
        let words = title.words.clone();
        let open = |go, current: Option<&'static str>, words: String| {
            Go::tap(
                Some(go),
                "item-title item-open tap",
                vec![text(words)],
                |e, _| e.set(Attr::AriaCurrent, current),
            )
        };
        let title = match self.opens {
            Opens::Nothing => view! { P "item-title" [title.words] },
            Opens::Another(go) => open(go, None, title.words),
            Opens::Current(go) => open(go, Some("true"), title.words),
        };
        let press = self.press.map(|(label, press)| {
            let (class, go) = match press {
                Press::Sends(act) => ("button item-press tap", Some(Go::Act(act))),
                Press::Spent => ("button item-press item-spent tap", None),
            };
            // The label first, so that a person who speaks to the page can name what they see.
            let name = format!("{label}, {words}");
            let button = Go::tap(go, class, vec![text(label)], |e, _| {
                e.set(Attr::AriaLabel, name)
            });
            ("press".to_owned(), button)
        });
        let measure = self.measure.into_iter().flat_map(|(value, places)| {
            let scale = places.draw().map(|scale| ("scale".to_owned(), scale));
            std::iter::once(("value".to_owned(), view! { P "item-value" [value] })).chain(scale)
        });
        let parts = std::iter::once(("title".to_owned(), title))
            .chain(measure)
            .chain([("facts".to_owned(), facts)]);
        el(Tag::Div)
            .set(Attr::Class, "item")
            .named(parts.chain(press))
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
    let drawn = |item: Item<()>, mark| Node::from(rows([("item", item.draw(mark))]));
    let long = || {
        item(
            Title::new("Lemon and chickpea traybake with charred greens and a herb dressing")
                .facts(["40 min", "Dinner"]),
        )
        .opens(Go::Act(()))
    };
    crate::catalogue::states(
        "item",
        [
            ("measured", compared()),
            (
                "measured, against a line and with where it stood before",
                judged(),
            ),
            ("measured, a list of fourteen", fourteen()),
            ("measured, with long names", long_names()),
            ("measured, with facts", recounted()),
            ("plain", drawn(item("Rhubarb fool"), Mark::Quiet)),
            ("with facts", drawn(facts(), Mark::Quiet)),
            ("opens", drawn(open(), Mark::Quiet)),
            ("the current one, among others", current()),
            ("current, refused and measured", current_marked()),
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
                "opens, and its press is spent",
                drawn(open().spent("Done"), Mark::Quiet),
            ),
            (
                "a long title that wraps, with its press and with it spent",
                Node::from(rows([
                    ("pressed", long().press("Done", ()).draw(Mark::Quiet)),
                    ("spent", long().spent("Done").draw(Mark::Quiet)),
                ])),
            ),
            ("with a time", timed()),
            (
                "opens, with a link longer than its line among its facts",
                drawn(
                    item(Title::new("Spare key").facts([Sentence::from([
                        "Written down in ".into(),
                        link(
                            "everything about the second stone by the door, where the ivy starts",
                            "#stone",
                        ),
                    ])]))
                    .opens(Go::Act(())),
                    Mark::Quiet,
                ),
            ),
            (
                "opens, with links among its facts",
                drawn(
                    item(
                        Title::new("Spare key")
                            .facts([
                                Sentence::from(["Belongs to ".into(), link("Ada", "#ada")]),
                                Sentence::from([
                                    "Lives in ".into(),
                                    link("the kitchen", "#kitchen"),
                                ]),
                            ])
                            .when("since May"),
                    )
                    .opens(Go::Act(())),
                    Mark::Quiet,
                ),
            ),
        ],
    )
}

/// A list whose second row is open.
fn current() -> Node<()> {
    let dish = |name, facts| item::<()>(Title::new(name).facts([facts])).press("Cancel", ());
    rows([
        (
            "before",
            dish("Pear porridge", "15 min")
                .opens(Go::Act(()))
                .draw(Mark::Quiet),
        ),
        (
            "open",
            dish("Rhubarb fool", "40 min")
                .current(Go::Act(()))
                .draw(Mark::Quiet),
        ),
        (
            "after",
            dish("Leek soup", "30 min")
                .opens(Go::Act(()))
                .draw(Mark::Quiet),
        ),
    ])
    .into()
}

/// The open row when its write was refused, and when it is measured.
fn current_marked() -> Node<()> {
    let refused = Mark::Refused {
        words: "The store kept the older copy.",
    };
    let toast = item::<()>(Title::new("Plain toast").facts(["5 min"])).current(Go::Act(()));
    let noodles = item::<()>("Cold sesame noodles")
        .measured("43%", Share::clamped(0.43))
        .current(Go::Act(()));
    crate::column([
        ("refused", rows([("row", toast.draw(refused))]).into()),
        (
            "measured",
            rows([("row", noodles.draw(Mark::Quiet))]).into(),
        ),
    ])
}

fn timed() -> Node<()> {
    let title = |words| Title::new(words).facts(["Balcony", "Every second day"]);
    let at = title("Lemon tree watered").when(Moment(1_737_399_840_000));
    let since =
        title("The lemon tree moved out of the kitchen and to the balcony").when("since May");
    let words =
        |title: &str| Title::new(title).when("in the week before the first frost of the year");
    Node::from(rows([
        ("at", item(at.clone()).opens(Go::Act(())).draw(Mark::Quiet)),
        ("late", item(at).opens(Go::Act(())).draw(Mark::StillTrying)),
        ("since", item(since).press("Done", ()).draw(Mark::Quiet)),
        ("words", item(words("Knives sharpened")).draw(Mark::Quiet)),
        (
            "crowded",
            item(words("Rosemary and thyme repotted"))
                .opens(Go::Act(()))
                .press("Ask again tomorrow", ())
                .draw(Mark::Quiet),
        ),
        (
            "measured",
            item(title("Basil").when("since May"))
                .measured("3 cm", Share::FULL)
                .draw(Mark::Quiet),
        ),
    ]))
}

fn compared() -> Node<()> {
    let compared = [
        ("Pear porridge", "82%", 0.82),
        ("Rhubarb fool", "41%", 0.41),
        (
            "Lemon and chickpea traybake with charred greens",
            "7%",
            0.07,
        ),
        ("Plain toast", "0%", 0.0),
    ];
    rows(compared.map(|(name, value, share)| {
        (
            name,
            item(name)
                .measured(value, Share::clamped(share))
                .draw(Mark::Quiet),
        )
    }))
    .into()
}

fn unanswered() -> Reading<Share> {
    Reading::Error {
        e: "no answer".to_owned(),
    }
}

/// Names of one to five words, one value that can still come and one that will not.
fn fourteen() -> Node<()> {
    let dishes = [
        ("Pear porridge", 0.82),
        ("Rhubarb fool with cream", 0.77),
        ("Leek and potato soup", 0.71),
        ("Plain toast", 0.66),
        ("Chickpea traybake with charred greens", 0.61),
        ("Cold sesame noodles", 0.54),
        ("Apple and oat crumble", 0.49),
        ("Barley risotto", 0.43),
        ("Smoked bean stew", 0.38),
        ("Flatbread with green sauce", 0.31),
        ("Buckwheat pancakes", 0.22),
        ("Beetroot salad", 0.14),
    ];
    let known = dishes.map(|(name, share)| {
        let share = Share::clamped(share);
        let words = format!("{:.0}%", share.get() * 100.0);
        (name, item(name).measured(words, share))
    });
    let others = [
        (
            "Lentil and walnut loaf",
            item("Lentil and walnut loaf").measured("running", Reading::Loading),
        ),
        (
            "Iced mint tea",
            item(Title::new("Iced mint tea").facts(["Nobody gave an answer."]))
                .measured("no answer", unanswered()),
        ),
    ];
    rows(
        known
            .into_iter()
            .chain(others)
            .map(|(key, item)| (key, item.draw(Mark::Quiet))),
    )
    .into()
}

/// Rows that are read as well as compared: each has two or three lines of facts under its bar at a phone's width.
fn recounted() -> Node<()> {
    let dishes = [
        (
            "Pear porridge",
            0.82,
            [
                "Cooked nine times since spring",
                "Four people would cook it again",
                "Takes a quarter of an hour",
            ],
        ),
        (
            "Leek and potato soup",
            0.61,
            [
                "Cooked twice, both times on a cold evening",
                "Ada would add more pepper",
                "Freezes well",
            ],
        ),
        (
            "Cold sesame noodles",
            0.43,
            [
                "Cooked once",
                "Nobody has said whether they would cook it again",
                "Needs one pan",
            ],
        ),
    ];
    rows(dishes.map(|(name, share, facts)| {
        let row = item(Title::new(name).facts(facts))
            .measured(format!("{:.0}%", share * 100.0), Share::clamped(share));
        (name, row.draw(Mark::Quiet))
    }))
    .into()
}

/// Names of three to five words, which a wide list has on one line beside their bars; one longer than the names' share; a value
/// that can still come and one that will not.
fn long_names() -> Node<()> {
    let named = |name| item::<()>(name);
    let shared = |name, value, share| (name, named(name).measured(value, Share::clamped(share)));
    let dishes = [
        shared("Pear porridge with toasted oats", "82%", 0.82),
        shared("Leek and potato soup", "61%", 0.61),
        shared("Chickpea traybake with greens", "43%", 0.43),
        shared(
            "Lemon and chickpea traybake with charred greens and a herb dressing",
            "22%",
            0.22,
        ),
        (
            "Lentil and walnut loaf",
            named("Lentil and walnut loaf").measured("running", Reading::Loading),
        ),
        (
            "Iced mint and lime tea",
            named("Iced mint and lime tea").measured("no answer", unanswered()),
        ),
    ];
    rows(dishes.map(|(key, item)| (key, item.draw(Mark::Quiet)))).into()
}

fn judged() -> Node<()> {
    let at = Share::clamped;
    let held = |share, sign| Places::from(at(share)).with(sign, at(0.8));
    let judged = [
        (
            "reached",
            item(Title::new("Pear porridge").facts(["Four people would cook it again."]))
                .measured(
                    "0.86",
                    held(0.86, Sign::Against).with(Sign::Before, at(0.6)),
                )
                .opens(Go::Act(())),
        ),
        (
            "short",
            item(
                Title::new("Rhubarb fool")
                    .facts(["Two people found it too sour, and one has not answered."]),
            )
            .measured("0.55", held(0.55, Sign::Short).with(Sign::Before, at(0.7)))
            .opens(Go::Act(())),
        ),
        (
            "at the line",
            item("Leek soup")
                .measured("0.80", held(0.8, Sign::Against))
                .opens(Go::Act(())),
        ),
        (
            "running",
            item(Title::new("Plain toast").facts(["Asked an hour ago."]))
                .measured(
                    "running",
                    Places::from(Reading::Loading)
                        .with(Sign::Against, at(0.8))
                        .with(Sign::Before, at(0.4)),
                )
                .opens(Go::Act(())),
        ),
        (
            "no answer",
            item("Cold tea")
                .measured("no answer", unanswered())
                .press("Ask again", ()),
        ),
    ];
    rows(judged.map(|(key, item)| (key, item.draw(Mark::Quiet)))).into()
}
