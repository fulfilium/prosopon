//! A list of rows that is always one of three things: waiting for its answer, answered with nothing, or rows.
//!
//! The rows are drawn by [`over`], the one operation that draws a part through an optic, so a row's mark, its
//! key and its look come from the same places as anywhere else. A list is a traversal under the pile's prism, and
//! [`grouped`] is a traversal of traversals.

use std::collections::BTreeMap;
use std::fmt::Debug;
use std::hash::Hash;

use partnames::node::{lazy, text};
use partnames::optic::{All, Draw, Optic, Rows, over};
use partnames::state::{KnownPart, Part};
use partnames::{Attr, Node, Tag, view};

use crate::button::button;
use crate::catalogue::Catalogued;
use crate::go::Go;
use crate::label::Label;
use crate::layout::{self, column, rows, section};
use crate::senses::heard_only;

/// Whether the answer the rows come from has come.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answered {
    Waiting,
    In,
}

impl Answered {
    /// A part the store computes has no answer until it has heads. A part of the person's own is always `In`.
    #[must_use]
    pub fn of<P: Part>(part: &KnownPart<P>) -> Self {
        if part.at.is_none() {
            Answered::Waiting
        } else {
            Answered::In
        }
    }
}

/// What a list has to show: nothing yet, nothing at all, or its rows.
pub enum Pile<R> {
    Loading,
    Empty,
    Rows(R),
}

impl<R> Pile<R> {
    pub(crate) fn of(answered: Answered, rows: R, is_empty: impl Fn(&R) -> bool) -> Self {
        match answered {
            Answered::Waiting => Pile::Loading,
            Answered::In if is_empty(&rows) => Pile::Empty,
            Answered::In => Pile::Rows(rows),
        }
    }
}

/// What a list says when it has no rows, and what the person can do about it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Empty<M> {
    Words(String),
    Press(String, Label, Go<M>),
}

impl<M> From<&str> for Empty<M> {
    fn from(words: &str) -> Self {
        Self::Words(words.to_owned())
    }
}

impl<M> From<String> for Empty<M> {
    fn from(words: String) -> Self {
        Self::Words(words)
    }
}

const LOADING: &str = "Loading…";

/// The one region that tells the person why there are no rows, announced politely by a reader.
fn status<M>(words: Vec<Node<M>>) -> Node<M> {
    view! { P "status" {Attr::Role => "status"} [words] }
}

/// The pile without rows: the status line, and under it what else there is. The line keeps its place from the wait
/// to the answer, so a reader hears it change.
fn without_rows<M>(line: Node<M>, under: Vec<Node<M>>) -> Node<M> {
    view! { Div "pile-without" [line, under] }
}

/// Content that is coming where this stands, of a page or a region. Nothing shows for 300 ms, and then the wheel of a
/// press that waits, which is still under reduced motion. A screen reader hears `said` at once, one time.
///
/// ```
/// use components::waiting;
/// let region = waiting::<()>("Loading the letters\u{2026}");
/// ```
#[must_use]
pub fn waiting<M>(said: impl Into<String>) -> Node<M> {
    // The wheel is beside the status line and not on it: a reader holds back what an `aria-busy` region says.
    let wheel = view! { Div "awaiting" {Attr::Unfinished => "true"} };
    without_rows(status(vec![heard_only(said)]), vec![wheel])
}

impl<R> Pile<R> {
    /// `full` draws the rows when there are any.
    pub(crate) fn draw<M: Clone + 'static>(
        self,
        empty: Empty<M>,
        full: impl FnOnce(R) -> Node<M>,
    ) -> Node<M> {
        match self.rows(empty) {
            Ok(rows) => full(rows),
            Err(status) => status,
        }
    }

    /// The rows, or the status that stands where they would.
    pub(crate) fn rows<M: Clone + 'static>(self, empty: Empty<M>) -> Result<R, Node<M>> {
        Err(match self {
            Pile::Loading => waiting(LOADING),
            Pile::Empty => {
                let (words, press) = match empty {
                    Empty::Words(words) => (words, Vec::new()),
                    Empty::Press(words, label, go) => (words, vec![button(label, go)]),
                };
                without_rows(status(vec![text(words)]), press)
            }
            Pile::Rows(rows) => return Ok(rows),
        })
    }
}

/// The rows as one lazy part, and each of them a lazy part in it.
pub(crate) fn pile<K, F, W, C, M>(
    class: &'static str,
    own: &'static str,
    rows: Rows<K, F, W, C, M>,
) -> Node<M>
where
    K: Clone + Hash + 'static,
    F: Hash + 'static,
    W: Clone + Hash + 'static,
    C: 'static,
    M: 'static,
{
    lazy(
        |(class, own, rows)| layout::pile(Tag::Ul, class, own, rows.draw()),
        (class, own, rows),
    )
}

/// The foci of `optic` in `a`, one row each, as a list of `class`: the rows when there are any, otherwise one
/// status line, `empty` once the answer is in and a wait before it. `part` draws a focus under its mark, and reads
/// nothing but these and `with`. The list is drawn again only when one of its rows changed, and then only those rows.
/// `empty` is the words, or an [`Empty::Press`] with the act that mends it.
///
/// ```
/// use components::{Answered, label, list};
/// use std::collections::BTreeMap;
/// use viewtree::optic::All;
/// let people = BTreeMap::from([(1, "Ada"), (2, "Grace")]);
/// let rows = list(
///     &All::<BTreeMap<u8, &str>>::new(), &people, Answered::In, 0, "people", "No people yet.",
///     &(), |_, name, _, ()| label(*name),
///     |key| format!("person-{key}"),
///     |_, act: ()| act,
/// );
/// ```
///
/// With nothing to show and something to do about it:
///
/// ```
/// use components::{Answered, Empty, Go, label, list};
/// use std::collections::BTreeMap;
/// use viewtree::optic::All;
/// let none = Empty::Press("Nothing matches.".into(), "Clear".into(), Go::Act(()));
/// let rows = list(
///     &All::<BTreeMap<u8, &str>>::new(), &BTreeMap::new(), Answered::In, 0, "people", none,
///     &(), |_, name, _, ()| label(*name),
///     |key| format!("person-{key}"),
///     |_, act: ()| act,
/// );
/// ```
#[allow(clippy::too_many_arguments)]
pub fn list<A, O, W, C, M>(
    optic: &O,
    a: &A,
    answered: Answered,
    now: u64,
    class: &'static str,
    empty: impl Into<Empty<M>>,
    with: &W,
    part: Draw<O::Key, O::Focus, W, C>,
    name: fn(&O::Key) -> String,
    lift: fn(&O::Key, C) -> M,
) -> Node<M>
where
    O: Optic<A>,
    O::Key: Hash + 'static,
    O::Focus: Clone + Hash,
    W: Clone + Hash + 'static,
    C: 'static,
    M: Clone + 'static,
{
    let rows = over(optic, a, now, with, part, name, lift);
    Pile::of(answered, rows, Rows::is_empty).draw(empty.into(), |rows| pile("pile", class, rows))
}

/// Rows in groups: the foci of `optic` in `a` are split by `group_of` into one section each, in the groups' order,
/// and each section is a list of its rows drawn by [`over`], so a row has the mark `optic` gives its key.
/// A group is no row itself: a row after the last one in view is taken at once, also when its group is in view.
///
/// ```
/// use components::{Answered, grouped, label};
/// use std::collections::BTreeMap;
/// use viewtree::optic::All;
/// let people = BTreeMap::from([(1, ("Ada", "Analysts")), (2, ("Grace", "Compilers"))]);
/// let rows = grouped(
///     &All::<BTreeMap<u8, (&str, &str)>>::new(), &people, Answered::In, 0, "No people yet.",
///     |_, (_, group)| *group,
///     |group| group.to_string(),
///     &(), |_, (name, _), _, ()| label(*name),
///     |key| format!("person-{key}"),
///     |_, act: ()| act,
/// );
/// ```
#[allow(clippy::too_many_arguments)]
pub fn grouped<A, O, G, W, C, M>(
    optic: &O,
    a: &A,
    answered: Answered,
    now: u64,
    empty: impl Into<Empty<M>>,
    group_of: impl Fn(&O::Key, &O::Focus) -> G,
    heading: impl Fn(&G) -> String,
    with: &W,
    part: Draw<O::Key, O::Focus, W, C>,
    name: fn(&O::Key) -> String,
    lift: fn(&O::Key, C) -> M,
) -> Node<M>
where
    O: Optic<A>,
    O::Key: Hash + 'static,
    O::Focus: Clone + Hash,
    W: Clone + Hash + 'static,
    G: Ord + Debug,
    C: 'static,
    M: Clone + 'static,
{
    let rows = over(optic, a, now, with, part, name, lift);
    let sections: Vec<(String, Node<M>)> = rows
        .grouped(group_of)
        .into_iter()
        .map(|(g, rows)| {
            let section = section(heading(&g), pile("pile grouped", "", rows));
            (format!("{g:?}"), section)
        })
        .collect();
    Pile::of(answered, sections, Vec::is_empty).draw(empty.into(), column)
}

/// Each case of a plain list and a grouped one.
#[must_use]
pub(crate) fn catalogue() -> Vec<Catalogued> {
    type People = BTreeMap<u8, (&'static str, &'static str)>;
    let people: People = BTreeMap::from([
        (1, ("Ada", "Analysts")),
        (2, ("Grace", "Compilers")),
        (3, ("Edsger", "Compilers")),
    ]);
    let person: Draw<u8, (&'static str, &'static str), (), ()> =
        |_, (name, _), _, ()| crate::label(*name);
    let plain = |answered, items: &People| {
        list(
            &All::<People>::new(),
            items,
            answered,
            0,
            "people",
            "No people yet.",
            &(),
            person,
            |k| format!("person-{k}"),
            |_, m: ()| m,
        )
    };
    let by_group = |answered, items: &People| {
        grouped(
            &All::<People>::new(),
            items,
            answered,
            0,
            "No people yet.",
            |_, (_, group)| *group,
            |g| (*g).to_owned(),
            &(),
            person,
            |k| format!("person-{k}"),
            |_, m: ()| m,
        )
    };
    let drawn = |answered, people: &People, empty: Empty<()>| {
        rows(
            people
                .iter()
                .map(|(k, (name, _))| (format!("person-{k}"), crate::label(*name))),
        )
        .answered(answered, empty)
    };
    let none = BTreeMap::new();
    crate::catalogue::states(
        "list",
        [
            ("loading", plain(Answered::Waiting, &none)),
            ("empty", plain(Answered::In, &none)),
            (
                "empty with a press",
                list(
                    &All::<People>::new(),
                    &none,
                    Answered::In,
                    0,
                    "people",
                    Empty::Press(
                        "Nothing matches.".into(),
                        "Clear".into(),
                        Go::Link("#/".into()),
                    ),
                    &(),
                    person,
                    |k| format!("person-{k}"),
                    |_, m: ()| m,
                ),
            ),
            ("rows", plain(Answered::In, &people)),
            (
                "a region under a field, waiting",
                column([
                    (
                        "find",
                        crate::field(
                            &crate::Field::new(
                                "find",
                                "Find",
                                crate::Keyed::Line { most: None },
                                "Ada",
                            ),
                            |_| (),
                        ),
                    ),
                    ("found", waiting("Loading\u{2026}")),
                ]),
            ),
            (
                "drawn rows, loading",
                drawn(Answered::Waiting, &none, "No people yet.".into()),
            ),
            (
                "drawn rows, empty",
                drawn(Answered::In, &none, "No people yet.".into()),
            ),
            (
                "drawn rows, empty with a press",
                drawn(
                    Answered::In,
                    &none,
                    Empty::Press(
                        "Nothing matches.".into(),
                        "Clear".into(),
                        Go::Link("#/".into()),
                    ),
                ),
            ),
            (
                "drawn rows",
                drawn(Answered::In, &people, "No people yet.".into()),
            ),
            ("grouped loading", by_group(Answered::Waiting, &none)),
            ("grouped empty", by_group(Answered::In, &none)),
            ("grouped rows", by_group(Answered::In, &people)),
        ],
    )
}
