//! How views sit beside one another: runs of keyed views, and the named layouts that each hold a run.
//!
//! A key says which view this is among its siblings, so it is given where a view joins a run: a pair `(key, view)`,
//! an array or an iterator of pairs, or a [`Layout`] where some part may be absent. [`column`], [`row`], [`stack`],
//! [`tiles`] and [`wide_tiles`] each take a run and give the one view that holds it, which needs a key only when it joins a run of
//! its own. [`Layout`] is a monoid: [`Layout::empty`] is the run with no view, [`Layout::then`] puts one run after
//! another and keeps the order and the keys of both, and a part that comes or goes renames no other.

use std::collections::BTreeSet;

use partnames::node::{Child, el};
use partnames::part::el_for;
use partnames::{Attr, Node, Tag, view};

use crate::catalogue::Catalogued;
use crate::disclosure::{Fold, chevron, folding};
use crate::label::label;
use crate::lists::{Answered, Empty, Pile};

/// A run of keyed views, in the order they sit. Each key is given once in a run.
#[derive(Debug, Clone)]
pub struct Layout<M>(Vec<(String, Node<M>)>);

impl<M> Layout<M> {
    /// The run with no view: the unit of [`Layout::then`].
    #[must_use]
    pub const fn empty() -> Self {
        Self(Vec::new())
    }

    /// This run, then `view` under `key`; an absent view adds nothing.
    #[must_use]
    pub fn with(mut self, key: impl Into<String>, view: impl Into<Option<Node<M>>>) -> Self {
        self.0.extend(view.into().map(|view| (key.into(), view)));
        self
    }

    /// This run, then `next`.
    #[must_use]
    pub fn then(mut self, next: Self) -> Self {
        self.0.extend(next.0);
        self
    }
}

impl<M> Default for Layout<M> {
    fn default() -> Self {
        Self::empty()
    }
}

impl<M> IntoIterator for Layout<M> {
    type Item = (String, Node<M>);
    type IntoIter = std::vec::IntoIter<Self::Item>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

/// The one view of `class` that holds the run.
fn holding<K: Into<String>, M>(
    class: &'static str,
    parts: impl IntoIterator<Item = (K, Node<M>)>,
) -> Node<M> {
    let parts = parts.into_iter().map(|(key, view)| (key.into(), view));
    el(Tag::Div).set(Attr::Class, class).named(parts).node()
}

/// `parts`, one under another.
///
/// ```
/// use components::{Layout, column, label};
/// let names = column([("ada", label::<()>("Ada")), ("grace", label("Grace"))]);
/// let maybe = column(Layout::<()>::empty().with("ada", label("Ada")).with("grace", None));
/// ```
#[must_use]
pub fn column<K: Into<String>, M>(parts: impl IntoIterator<Item = (K, Node<M>)>) -> Node<M> {
    holding("layout-column", parts)
}

/// The list of `class`, and of the page's own words, that holds the run, each part in a row of its own.
pub(crate) fn pile<K: Into<String>, M>(
    tag: Tag,
    class: &str,
    own: &str,
    parts: impl IntoIterator<Item = (K, Node<M>)>,
) -> Node<M> {
    let rows = parts
        .into_iter()
        .map(|(key, part)| (key.into(), view! { Li "" [part] }));
    // Safari takes a list that draws no markers for no list, unless it is told.
    el_for(tag, class, own)
        .set(Attr::Role, "list")
        .rows(rows)
        .node()
}

/// Things of one kind, one under another: a list with a row for each part. The look draws what parts two rows.
///
/// A row is news: what another person changes in a row that is in view waits until the reader asks for it. The parts of
/// a [`column`] are the page's own.
///
/// The answer is the list as a value: it is drawn whole where a node is wanted (`into`, `view!`, [`section`]).
///
/// ```
/// use components::{Tick, checkbox, rows};
/// let shopping = rows([("oats", checkbox("80 g oats", Tick::Off, "oats")), ("milk", checkbox("250 ml milk", Tick::On, "milk"))]);
/// ```
pub fn rows<K: Into<String>, M>(parts: impl IntoIterator<Item = (K, Node<M>)>) -> Rows<M> {
    Rows(
        parts
            .into_iter()
            .map(|(key, part)| (key.into(), part))
            .collect(),
    )
}

/// The key of the line a cut list puts between its first rows and the rest, which no part of a page is named.
const LINE: &str = "\u{1f}first";

/// What [`rows`] answers.
#[derive(Debug, Clone)]
#[must_use]
pub struct Rows<M>(Vec<(String, Node<M>)>);

impl<M: Clone + 'static> Rows<M> {
    /// The list once it is known whether its answer has come: the rows, or in their place what [`list`](crate::list)
    /// shows, a wait before the answer and `empty` when it holds none.
    ///
    /// ```
    /// use components::{Answered, label, rows};
    /// let parts: [(&str, _); 0] = [];
    /// let none = rows::<_, ()>(parts).answered(Answered::In, "No people yet.");
    /// ```
    #[must_use]
    pub fn answered(self, answered: Answered, empty: impl Into<Empty<M>>) -> Node<M> {
        Pile::of(answered, self, |rows| rows.0.is_empty()).draw(empty.into(), Node::from)
    }
}

impl<M> Rows<M> {
    /// The first `n` rows and a line for the rest.
    ///
    /// The line is in the list, under row `n`. Shut, it says how many more there are; open, "Show fewer". It sends
    /// `flip`, on which the page flips `fold`. A list of `n` rows or fewer is the list, with no line.
    pub fn first(self, n: usize, fold: Fold, flip: M) -> Node<M> {
        let mut parts = self.0;
        let mut named = BTreeSet::new();
        parts.retain(|(key, _)| named.insert(key.clone()));
        if parts.len() <= n {
            return Rows(parts).into();
        }
        let rest = parts.split_off(n);
        let (words, shown) = match fold {
            Fold::Shut => (format!("{} more", rest.len()), Vec::new()),
            Fold::Open => ("Show fewer".to_owned(), rest),
        };
        let line = folding(el(Tag::Button), "tap fold", fold, flip)
            .child(words.as_str())
            .child(chevron())
            .node();
        parts.push((LINE.to_owned(), line));
        parts.extend(shown);
        Rows(parts).into()
    }
}

impl<M> From<Rows<M>> for Node<M> {
    fn from(Rows(parts): Rows<M>) -> Self {
        pile(Tag::Ul, "pile", "", parts)
    }
}

impl<M> Child<M> for Rows<M> {
    fn add_to(self, to: &mut Vec<Node<M>>) {
        to.push(self.into());
    }
}

/// Steps in order: [`rows`] with a number before each.
///
/// ```
/// use components::{label, numbered};
/// let steps = numbered::<_, ()>([("boil", label("Boil the water")), ("salt", label("Salt it"))]);
/// ```
#[must_use]
pub fn numbered<K: Into<String>, M>(parts: impl IntoIterator<Item = (K, Node<M>)>) -> Node<M> {
    pile(Tag::Ol, "pile numbered", "", parts)
}

/// A group of a page: a heading, and what stands under it.
///
/// ```
/// use components::{label, numbered, section};
/// let method = section::<()>("Method", numbered([("boil", label("Boil the water"))]));
/// ```
#[must_use]
pub fn section<M>(heading: impl Into<String>, body: impl Into<Node<M>>) -> Node<M> {
    view! { Section "group" [view! { H2 "heading" [heading.into()] }, body.into()] }
}

/// What a page is read by, then what it leads to: one under another, and beside one another on a wide screen, where the
/// title of a page that leads nowhere back stands over the first.
///
/// ```
/// use components::{halves, label};
/// let shelf = halves([("search", label::<()>("Search")), ("found", label("Pancakes"))]);
/// ```
#[must_use]
pub fn halves<K: Into<String>, M>(parts: impl IntoIterator<Item = (K, Node<M>)>) -> Node<M> {
    holding("layout-column layout-halves", parts)
}

/// `parts`, one beside another.
///
/// ```
/// use components::{label, row};
/// let names = row([("ada", label::<()>("Ada")), ("grace", label("Grace"))]);
/// ```
#[must_use]
pub fn row<K: Into<String>, M>(parts: impl IntoIterator<Item = (K, Node<M>)>) -> Node<M> {
    holding("layout-row", parts)
}

/// `parts`, one over another in the same place.
///
/// ```
/// use components::{label, stack};
/// let names = stack([("ada", label::<()>("Ada")), ("grace", label("Grace"))]);
/// ```
#[must_use]
pub fn stack<K: Into<String>, M>(parts: impl IntoIterator<Item = (K, Node<M>)>) -> Node<M> {
    holding("layout-stack", parts)
}

/// `parts`, as small cells.
///
/// ```
/// use components::{label, tiles};
/// let names = tiles([("ada", label::<()>("Ada")), ("grace", label("Grace"))]);
/// ```
#[must_use]
pub fn tiles<K: Into<String>, M>(parts: impl IntoIterator<Item = (K, Node<M>)>) -> Node<M> {
    holding("layout-tiles", parts)
}

/// `parts`, in wide cells.
///
/// For things such as a picture with its words, or a list under its heading: cells of at least 21rem, as many beside
/// each other as there is room for, and one on a phone. One part alone keeps the width of one cell, and two or more
/// share the line. A page that holds them is wide enough for three.
///
/// ```
/// use components::{label, wide_tiles};
/// let shelf = wide_tiles([("ada", label::<()>("Ada"))]);
/// ```
#[must_use]
pub fn wide_tiles<K: Into<String>, M>(parts: impl IntoIterator<Item = (K, Node<M>)>) -> Node<M> {
    holding("layout-tiles wide", parts)
}

fn names() -> [(&'static str, Node<()>); 3] {
    ["Ada", "Grace", "Edsger"].map(|name| (name, label(name)))
}

/// A box with a count pinned to its corner: the second part sits over the first.
fn badged() -> [(&'static str, Node<()>); 2] {
    [
        ("box", view! { Div "stack-box" [label("Inbox")] }),
        ("badge", view! { P "stack-badge" ["3"] }),
    ]
}

/// The first `n` steps of a method, the second of them long enough to wrap.
fn steps(n: usize) -> impl Iterator<Item = (String, Node<()>)> {
    (1..=n).map(|n| {
        let words = match n {
            2 => "Simmer the oats in the milk with the salt, stirring often, until it is thick.",
            _ => "Slice the pear.",
        };
        (n.to_string(), label(words))
    })
}

/// The first `n` of five lists, each under its heading.
fn shelves(n: usize) -> impl Iterator<Item = (&'static str, Node<()>)> {
    ["Breakfast", "Lunch", "Dinner", "Baking", "Drinks"]
        .into_iter()
        .take(n)
        .map(|shelf| (shelf, section(shelf, rows(names()))))
}

/// Each named layout over the same three labels, numbered steps, and the empty one.
#[must_use]
pub(crate) fn catalogue() -> Vec<Catalogued> {
    let framed = |layout: Node<()>| view! { Div "frame" [layout] };
    crate::catalogue::states(
        "layout",
        [
            ("column", framed(column(names()))),
            ("row", framed(row(names()))),
            ("stack", framed(stack(badged()))),
            ("tiles", framed(tiles(names()))),
            ("wide tiles: one", framed(wide_tiles(shelves(1)))),
            ("wide tiles: two", framed(wide_tiles(shelves(2)))),
            ("wide tiles: five", framed(wide_tiles(shelves(5)))),
            ("rows", framed(rows(names()).into())),
            (
                "rows: the first two, shut",
                framed(rows(steps(5)).first(2, Fold::Shut, ())),
            ),
            (
                "rows: the first two, open",
                framed(rows(steps(5)).first(2, Fold::Open, ())),
            ),
            (
                "rows: the first three of three",
                framed(rows(steps(3)).first(3, Fold::Shut, ())),
            ),
            ("numbered: one step", framed(numbered(steps(1)))),
            ("numbered: three, one long", framed(numbered(steps(3)))),
            ("numbered: twelve", framed(numbered(steps(12)))),
            (
                "two sections",
                framed(column([
                    ("who", section("Ingredients", rows(names()))),
                    ("how", section("Method", numbered(steps(3)))),
                ])),
            ),
            (
                "halves",
                framed(halves([
                    ("who", section("Ingredients", rows(names()))),
                    ("how", section("Method", numbered(steps(3)))),
                ])),
            ),
            ("empty", framed(column(Layout::empty()))),
        ],
    )
}
