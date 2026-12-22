//! A list of rows that is always one of three things: waiting for its answer, answered with nothing, or rows.
//!
//! The rows are drawn by [`over`], the one operation that draws a part through an optic, so a row's mark, its
//! key and its look come from the same places as anywhere else. A list is a traversal under the pile's prism, and
//! [`grouped`] is a traversal of traversals.

use std::collections::BTreeMap;
use std::fmt::Debug;

use viewtree::gap::Mark;
use viewtree::optic::{All, Optic, over};
use viewtree::state::{KnownPart, Part};
use viewtree::{Attr, Node, view};

use crate::catalogue::Catalogued;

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

const LOADING: &str = "Loading…";
/// The class every list of rows carries, which gives it one row per line.
const PILE: &str = "pile";

/// The one region that tells the person why there are no rows, announced politely by a reader.
fn status<M>(words: &str) -> Node<M> {
    view! { P "status" {Attr::Role => "status"} [words] }
}

impl<M: 'static> Pile<Vec<(String, Node<M>)>> {
    fn draw(self, class: &'static str, empty: &str) -> Node<M> {
        match self {
            Pile::Loading => status(LOADING),
            Pile::Empty => status(empty),
            Pile::Rows(rows) => view! { Ul {Attr::Class => format!("{PILE} {class}")} => rows },
        }
    }
}

/// The foci of `optic` in `a`, one row each, as a list of `class`: the rows when there are any, otherwise one
/// status line, `empty` once the answer is in and a wait before it. `part` draws a focus under its mark.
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
#[allow(clippy::too_many_arguments)]
pub fn list<A, O, C, M>(
    optic: &O,
    a: &A,
    answered: Answered,
    now: u64,
    class: &'static str,
    empty: &str,
    part: impl for<'a> Fn(&'a O::Key, &'a O::Focus, Mark<'a>) -> Node<C>,
    name: impl Fn(&O::Key) -> String,
    lift: impl Fn(&O::Key, C) -> M + Clone + 'static,
) -> Node<M>
where
    O: Optic<A>,
    O::Key: 'static,
    C: 'static,
    M: 'static,
{
    let rows = match answered {
        Answered::Waiting => Vec::new(),
        Answered::In => over(optic, a, now, part, name, lift),
    };
    Pile::of(answered, rows, Vec::is_empty).draw(class, empty)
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
    empty: &str,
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
    M: 'static,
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
    Pile::of(answered, sections, Vec::is_empty).draw("groups", empty)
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
            ("rows", plain(Answered::In, &people)),
            ("grouped loading", by_group(Answered::Waiting, &none)),
            ("grouped empty", by_group(Answered::In, &none)),
            ("grouped rows", by_group(Answered::In, &people)),
        ],
    )
}
