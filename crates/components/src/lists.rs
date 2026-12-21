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
    /// A part the store computes has no answer until it has heads. A part of the person's own has one from the start.
    #[must_use]
    pub fn of<P: Part>(part: &KnownPart<P>, computed: Computed) -> Self {
        match computed {
            Computed::ByStore if part.at.is_none() => Answered::Waiting,
            Computed::ByStore | Computed::Here => Answered::In,
        }
    }
}

/// Where a part's value comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Computed {
    /// By the store of record, so it is unknown until the first answer.
    ByStore,
    /// By this page, so it is always known.
    Here,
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

/// The one region that tells the person why there are no rows, announced politely by a reader.
fn status<M>(words: &str) -> Node<M> {
    view! { P "status" {Attr::Role => "status"} [words] }
}

impl<M: 'static> Pile<Vec<(String, Node<M>)>> {
    fn draw(self, class: &'static str, empty: &str) -> Node<M> {
        match self {
            Pile::Loading => status(LOADING),
            Pile::Empty => status(empty),
            Pile::Rows(rows) => view! { Ul {Attr::Class => class} => rows },
        }
    }
}

/// The foci of `optic` in `a`, one row each, as a list of `class`: the rows when there are any, otherwise one
/// status line, `empty` once the answer is in and a wait before it. `part` draws a focus under its mark.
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

/// Rows in groups: `items` are split by `group_of` into one section each, in the groups' order, and each section is a
/// list of its rows by `row`. The outer traversal walks the groups and the inner one the rows of a group.
pub fn grouped<K, T, G, M>(
    items: &BTreeMap<K, T>,
    answered: Answered,
    empty: &str,
    group_of: impl Fn(&K, &T) -> G,
    heading: impl Fn(&G) -> String,
    row: impl Fn(&K, &T) -> Node<M>,
) -> Node<M>
where
    K: Clone + Ord + Debug + 'static,
    T: Clone + 'static,
    G: Clone + Ord + Debug + 'static,
    M: 'static,
{
    let mut groups: BTreeMap<G, BTreeMap<K, T>> = BTreeMap::new();
    for (k, t) in items {
        groups
            .entry(group_of(k, t))
            .or_default()
            .insert(k.clone(), t.clone());
    }
    let sections = match answered {
        Answered::Waiting => Vec::new(),
        Answered::In => over(
            &All::<BTreeMap<G, BTreeMap<K, T>>>::new(),
            &groups,
            0,
            |g, members, _| {
                let rows = over(
                    &All::<BTreeMap<K, T>>::new(),
                    members,
                    0,
                    |k, t, _| row(k, t),
                    |k| format!("{k:?}"),
                    |_, m| m,
                );
                view! { Section "group" [
                    view! { H3 "group-heading" [heading(g)] },
                    view! { Ul "grouped" => rows },
                ] }
            },
            |g| format!("{g:?}"),
            |_, m| m,
        ),
    };
    Pile::of(answered, sections, Vec::is_empty).draw("groups", empty)
}

/// Each case of a plain list and a grouped one.
#[must_use]
pub(crate) fn catalogue() -> Vec<Catalogued> {
    let people: BTreeMap<u8, (&'static str, &'static str)> = BTreeMap::from([
        (1, ("Ada", "Analysts")),
        (2, ("Grace", "Compilers")),
        (3, ("Edsger", "Compilers")),
    ]);
    let plain = |answered, items: &BTreeMap<u8, (&'static str, &'static str)>| {
        list(
            &All::<BTreeMap<u8, (&'static str, &'static str)>>::new(),
            items,
            answered,
            0,
            "people",
            "No people yet.",
            |_, (name, _), _| crate::label(*name),
            |k| format!("person-{k}"),
            |_, m: ()| m,
        )
    };
    let by_group = |answered, items: &BTreeMap<u8, (&'static str, &'static str)>| {
        grouped(
            items,
            answered,
            "No people yet.",
            |_, (_, group)| *group,
            |g| (*g).to_owned(),
            |_, (name, _)| crate::label(*name),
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
