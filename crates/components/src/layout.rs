//! How views sit beside one another: one monoid, and the four named layouts as values of it.
//!
//! A [`Layout`] is a run of keyed views. [`Layout::empty`] is the run with no view, [`Layout::then`] puts one run
//! after another, and the two keep the order and the keys of what they join, so `empty` changes nothing and a
//! chain of `then` reads the same however it is bracketed. [`column`], [`row`], [`stack`] and [`tiles`] each take a
//! run and give a run of one view that holds it, so a layout inside a layout is the same type again.

use viewtree::{Node, view};

use crate::catalogue::Catalogued;
use crate::label::label;

/// The runs of keyed views a part draws, in the order they sit. Each key is given once in a run.
#[derive(Debug, Clone)]
pub struct Layout<M>(Vec<(String, Node<M>)>);

/// How the views of a layout sit inside the one that holds them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flow {
    /// One under another.
    Column,
    /// One beside another, onto the next line when the line is full.
    Row,
    /// One over another, in the same place.
    Stack,
    /// A grid of cells as many to a line as the width allows.
    Tiles,
}

impl Flow {
    const fn class(self) -> &'static str {
        match self {
            Self::Column => "layout-column",
            Self::Row => "layout-row",
            Self::Stack => "layout-stack",
            Self::Tiles => "layout-tiles",
        }
    }
}

impl<M> Layout<M> {
    /// The run with no view: the unit of [`Layout::then`].
    #[must_use]
    pub const fn empty() -> Self {
        Self(Vec::new())
    }

    /// The run of this one view, under `key`.
    #[must_use]
    pub fn one(key: impl Into<String>, view: Node<M>) -> Self {
        Self(vec![(key.into(), view)])
    }

    /// This run, then `next`.
    #[must_use]
    pub fn then(mut self, next: Self) -> Self {
        self.0.extend(next.0);
        self
    }

    /// This run as one view of `flow`, under `key`.
    #[must_use]
    pub fn within(self, flow: Flow, key: impl Into<String>) -> Self {
        Self::one(
            key,
            view! { Div {viewtree::Attr::Class => flow.class()} => self.0 },
        )
    }

    /// The views and their keys, in order.
    #[must_use]
    pub fn into_parts(self) -> Vec<(String, Node<M>)> {
        self.0
    }
}

impl<M> Default for Layout<M> {
    fn default() -> Self {
        Self::empty()
    }
}

impl<M> FromIterator<Self> for Layout<M> {
    fn from_iter<I: IntoIterator<Item = Self>>(runs: I) -> Self {
        runs.into_iter().fold(Self::empty(), Self::then)
    }
}

/// `parts`, one under another.
///
/// ```
/// use components::{Layout, label, column};
/// let names = column("names", [Layout::<()>::one("ada", label("Ada")), Layout::one("grace", label("Grace"))]);
/// ```
#[must_use]
pub fn column<M>(key: impl Into<String>, parts: impl IntoIterator<Item = Layout<M>>) -> Layout<M> {
    parts
        .into_iter()
        .collect::<Layout<M>>()
        .within(Flow::Column, key)
}

/// `parts`, one beside another.
///
/// ```
/// use components::{Layout, label, row};
/// let names = row("names", [Layout::<()>::one("ada", label("Ada")), Layout::one("grace", label("Grace"))]);
/// ```
#[must_use]
pub fn row<M>(key: impl Into<String>, parts: impl IntoIterator<Item = Layout<M>>) -> Layout<M> {
    parts
        .into_iter()
        .collect::<Layout<M>>()
        .within(Flow::Row, key)
}

/// `parts`, one over another in the same place.
///
/// ```
/// use components::{Layout, label, stack};
/// let names = stack("names", [Layout::<()>::one("ada", label("Ada")), Layout::one("grace", label("Grace"))]);
/// ```
#[must_use]
pub fn stack<M>(key: impl Into<String>, parts: impl IntoIterator<Item = Layout<M>>) -> Layout<M> {
    parts
        .into_iter()
        .collect::<Layout<M>>()
        .within(Flow::Stack, key)
}

/// `parts`, as a grid of cells.
///
/// ```
/// use components::{Layout, label, tiles};
/// let names = tiles("names", [Layout::<()>::one("ada", label("Ada")), Layout::one("grace", label("Grace"))]);
/// ```
#[must_use]
pub fn tiles<M>(key: impl Into<String>, parts: impl IntoIterator<Item = Layout<M>>) -> Layout<M> {
    parts
        .into_iter()
        .collect::<Layout<M>>()
        .within(Flow::Tiles, key)
}

fn names() -> Vec<Layout<()>> {
    ["Ada", "Grace", "Edsger"]
        .into_iter()
        .map(|name| Layout::one(name, label(name)))
        .collect()
}

/// A box with a count pinned to its corner: the second part sits over the first.
fn badged() -> Vec<Layout<()>> {
    vec![
        Layout::one("box", view! { Div "stack-box" [label("Inbox")] }),
        Layout::one("badge", view! { P "stack-badge" ["3"] }),
    ]
}

/// Each named layout over the same three labels, and the empty one.
#[must_use]
pub(crate) fn catalogue() -> Vec<Catalogued> {
    let drawn = |layout: Layout<()>| view! { Div "frame" => layout.into_parts() };
    crate::catalogue::states(
        "layout",
        [
            ("column", drawn(column("names", names()))),
            ("row", drawn(row("names", names()))),
            ("stack", drawn(stack("inbox", badged()))),
            ("tiles", drawn(tiles("names", names()))),
            ("empty", drawn(column("names", Vec::new()))),
        ],
    )
}
