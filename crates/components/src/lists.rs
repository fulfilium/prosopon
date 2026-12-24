//! A list of rows that is always one of three things: waiting for its answer, answered with nothing, or rows.
//!
//! The rows are drawn by [`over`], the one operation that draws a part through an optic, so a row's mark, its
//! key and its look come from the same places as anywhere else. A list is a traversal under the pile's prism, and
//! [`grouped`] is a traversal of traversals.

use std::collections::BTreeMap;
use std::fmt::Debug;

use viewtree::gap::Mark;
use viewtree::node::el;
use viewtree::optic::{All, Optic, over};
use viewtree::state::{KnownPart, Part};
use viewtree::{Attr, Node, Tag, view};

use crate::button::button;
use crate::catalogue::Catalogued;
use crate::go::Go;
use crate::label::Label;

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
    fn of(answered: Answered, rows: R, is_empty: impl Fn(&R) -> bool) -> Self {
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
/// The class every list of rows carries, which gives it one row per line.
const PILE: &str = "pile";

/// The one region that tells the person why there are no rows, announced politely by a reader.
fn status<M>(words: &str) -> Node<M> {
    view! { P "status" {Attr::Role => "status"} [words] }
}

/// The pile without rows: the status line, and beside it the press when there is one. The line keeps its place
/// from the wait to the answer, so a reader hears it change.
fn without_rows<M: Clone + 'static>(words: &str, press: Vec<Node<M>>) -> Node<M> {
    view! { Div "pile-without" [status(words), press] }
}

impl<M: Clone + 'static> Pile<Vec<(String, Node<M>)>> {
    /// `full` draws the rows when there are any.
    fn draw(
        self,
        empty: Empty<M>,
        full: impl FnOnce(Vec<(String, Node<M>)>) -> Node<M>,
    ) -> Node<M> {
        match self {
            Pile::Loading => without_rows(LOADING, Vec::new()),
            Pile::Empty => match empty {
                Empty::Words(words) => without_rows(&words, Vec::new()),
                Empty::Press(words, label, go) => without_rows(&words, vec![button(label, go)]),
            },
            Pile::Rows(rows) => full(rows),
        }
    }
}

/// The foci of `optic` in `a`, one row each, as a list of `class`: the rows when there are any, otherwise one
/// status line, `empty` once the answer is in and a wait before it. `part` draws a focus under its mark.
/// `empty` is the words, or an [`Empty::Press`] with the act that mends it.
///
/// ```
/// use components::{Answered, label, list};
/// use std::collections::BTreeMap;
/// use viewtree::optic::All;
/// let people = BTreeMap::from([(1, "Ada"), (2, "Grace")]);
/// let rows = list(
///     &All::<BTreeMap<u8, &str>>::new(), &people, Answered::In, 0, "people", "No people yet.",
///     |_, name, _| label(*name),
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
///     |_, name, _| label(*name),
///     |key| format!("person-{key}"),
///     |_, act: ()| act,
/// );
/// ```
#[allow(clippy::too_many_arguments)]
pub fn list<A, O, C, M>(
    optic: &O,
    a: &A,
    answered: Answered,
    now: u64,
    class: &'static str,
    empty: impl Into<Empty<M>>,
    part: impl for<'a> Fn(&'a O::Key, &'a O::Focus, Mark<'a>) -> Node<C>,
    name: impl Fn(&O::Key) -> String,
    lift: impl Fn(&O::Key, C) -> M + Clone + 'static,
) -> Node<M>
where
    O: Optic<A>,
    O::Key: 'static,
    C: 'static,
    M: Clone + 'static,
{
    let rows = match answered {
        Answered::Waiting => Vec::new(),
        Answered::In => over(optic, a, now, part, name, lift),
    };
    Pile::of(answered, rows, Vec::is_empty).draw(
        empty.into(),
        |rows| view! { Ul {Attr::Class => format!("{PILE} {class}")} => rows },
    )
}

/// The keys of `optic` that are in `keys`, in the optic's own order, with every focus and mark the optic's.
struct Within<'o, K, O> {
    optic: &'o O,
    keys: Vec<K>,
}

impl<A, O: Optic<A>> Optic<A> for Within<'_, O::Key, O> {
    type Key = O::Key;
    type Focus = O::Focus;
    fn keys(&self, _: &A) -> Vec<Self::Key> {
        self.keys.clone()
    }
    fn at<'a>(&self, a: &'a A, key: &Self::Key) -> Option<&'a Self::Focus> {
        self.optic.at(a, key)
    }
    fn mark<'a>(&self, a: &'a A, key: &Self::Key, now: u64) -> Mark<'a> {
        self.optic.mark(a, key, now)
    }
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
///     |_, (name, _), _| label(*name),
///     |key| format!("person-{key}"),
///     |_, act: ()| act,
/// );
/// ```
#[allow(clippy::too_many_arguments)]
pub fn grouped<A, O, G, C, M>(
    optic: &O,
    a: &A,
    answered: Answered,
    now: u64,
    empty: impl Into<Empty<M>>,
    group_of: impl Fn(&O::Key, &O::Focus) -> G,
    heading: impl Fn(&G) -> String,
    part: impl for<'a> Fn(&'a O::Key, &'a O::Focus, Mark<'a>) -> Node<C>,
    name: impl Fn(&O::Key) -> String,
    lift: impl Fn(&O::Key, C) -> M + Clone + 'static,
) -> Node<M>
where
    O: Optic<A>,
    O::Key: 'static,
    G: Ord + Debug,
    C: 'static,
    M: Clone + 'static,
{
    let mut groups: BTreeMap<G, Vec<O::Key>> = BTreeMap::new();
    if answered == Answered::In {
        for key in optic.keys(a) {
            if let Some(focus) = optic.at(a, &key) {
                groups.entry(group_of(&key, focus)).or_default().push(key);
            }
        }
    }
    let sections: Vec<(String, Node<M>)> = groups
        .into_iter()
        .map(|(g, keys)| {
            let rows = over(&Within { optic, keys }, a, now, &part, &name, lift.clone());
            let section = view! { Section "group" [
                view! { H3 "group-heading" [heading(&g)] },
                view! { Ul "pile grouped" => rows },
            ] };
            (format!("{g:?}"), section)
        })
        .collect();
    Pile::of(answered, sections, Vec::is_empty).draw(empty.into(), |groups| {
        el(Tag::Ul)
            .set(Attr::Class, "pile groups")
            .named(groups)
            .node()
    })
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
    let person = |_: &u8, (name, _): &(&'static str, &'static str), _: Mark<'_>| {
        view! { Li "person" [crate::label(*name)] }
    };
    let plain = |answered, items: &People| {
        list(
            &All::<People>::new(),
            items,
            answered,
            0,
            "people",
            "No people yet.",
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
            person,
            |k| format!("person-{k}"),
            |_, m: ()| m,
        )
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
                    person,
                    |k| format!("person-{k}"),
                    |_, m: ()| m,
                ),
            ),
            ("rows", plain(Answered::In, &people)),
            ("grouped loading", by_group(Answered::Waiting, &none)),
            ("grouped empty", by_group(Answered::In, &none)),
            ("grouped rows", by_group(Answered::In, &people)),
        ],
    )
}
