//! How views sit beside one another: runs of keyed views, and the four named layouts that each hold a run.
//!
//! A key says which view this is among its siblings, so it is given where a view joins a run: a pair `(key, view)`,
//! an array or an iterator of pairs, or a [`Layout`] where some part may be absent. [`column`], [`row`], [`stack`]
//! and [`tiles`] each take a run and give the one view that holds it, which needs a key only when it joins a run of
//! its own. [`Layout`] is a monoid: [`Layout::empty`] is the run with no view, [`Layout::then`] puts one run after
//! another and keeps the order and the keys of both, and a part that comes or goes renames no other.

use viewtree::{Attr, Node, view};

use crate::catalogue::Catalogued;
use crate::label::label;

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
    view! { Div {Attr::Class => class} => parts }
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

/// `parts`, as a grid of cells.
///
/// ```
/// use components::{label, tiles};
/// let names = tiles([("ada", label::<()>("Ada")), ("grace", label("Grace"))]);
/// ```
#[must_use]
pub fn tiles<K: Into<String>, M>(parts: impl IntoIterator<Item = (K, Node<M>)>) -> Node<M> {
    holding("layout-tiles", parts)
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

/// Each named layout over the same three labels, and the empty one.
#[must_use]
pub(crate) fn catalogue() -> Vec<Catalogued> {
    let framed = |layout| view! { Div "frame" [layout] };
    crate::catalogue::states(
        "layout",
        [
            ("column", framed(column(names()))),
            ("row", framed(row(names()))),
            ("stack", framed(stack(badged()))),
            ("tiles", framed(tiles(names()))),
            ("empty", framed(column(Layout::empty()))),
        ],
    )
}
