//! The law "a reading never moves the page": a reading is taken at once only when it leaves the window, the
//! rows the person can see, as it was. Otherwise it waits, and is counted in rows. A move of the address is no reading:
//! the person followed a link, went back or typed, so it is theirs ([`ReadAt::Own`](crate::ReadAt::Own)) and never waits.
//!
//! A row is an item of a list ([`Keying::Rows`]) and its subtree, named by the keys from the root down to it, so a
//! row of one list is not the row of another that happens to use the same key. A row inside a row is part of what
//! the outer row draws, and nothing asks about it by itself: it is in view only where the outer one is. The parts of
//! a layout ([`Keying::Named`]) are not rows: what comes between a list's last row and the box under it moves no
//! row. The window is the rows that intersect the viewport, in document order, and the painter names them from the
//! ids the browser reports ([`Painter::window`]).
//!
//! The window is kept when each of its rows is in the new view, in the same order, with the same rows between them,
//! each drawing exactly what it drew. Rows before the first or after the last may come, go, grow or move: the
//! browser's scroll anchoring holds the place, because the anchor is a window row and no window row changes.

use std::collections::{BTreeMap, BTreeSet};

use crate::node::{Keying, Kids, Node};
use crate::paint::{Painter, stays};

/// The keys from the root down to a row that is in no other row.
pub type Path = Vec<String>;

/// The rows in view, in document order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Window(pub(crate) Vec<Path>);

impl Window {
    #[must_use]
    pub fn paths(&self) -> &[Path] {
        &self.0
    }
}

/// What a reading does to the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Still {
    /// The window is as it was: take the reading.
    Taken,
    /// Something in the window would move or change, so the reading waits. `rows` is how many rows
    /// differ, at least one.
    Waiting { rows: u32 },
}

/// What the page tells its reader of what readings brought. A new row is one that no step of the person's own, no
/// answer to them and no load brought, and that has not been in view since: the page draws it out of view, or waits with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "host", derive(serde::Serialize, ts_rs::TS))]
#[cfg_attr(feature = "host", serde(tag = "type"))]
pub enum News {
    None,
    New {
        rows: u32,
    },
    /// No row is new, and the picture waits because `rows` rows would change, move or go.
    Changed {
        rows: u32,
    },
}

/// Whether the newest view may replace the one shown while `window` is on the screen. Rows in `window`
/// that the shown view no longer holds are not on the screen, and are not asked about.
#[must_use]
pub fn still<M: Clone>(shown: &Node<M>, newest: &Node<M>, window: &Window) -> Still {
    let (old, new) = (rows(shown), rows(newest));
    let differing = differing(&old, &new);

    let seen: Vec<&Path> = window
        .0
        .iter()
        .filter(|p| old.iter().any(|(q, _)| q == *p))
        .collect();
    // A viewport shows every row from the first window row to the last, whichever of them the report names.
    let run = |rows: &[(Path, Node<M>)]| -> Vec<Path> {
        let at = |p: Option<&&Path>| p.and_then(|p| rows.iter().position(|(q, _)| q == *p));
        match (at(seen.first()), at(seen.last())) {
            (Some(from), Some(to)) if from <= to => {
                rows[from..=to].iter().map(|(p, _)| p.clone()).collect()
            }
            _ => Vec::new(),
        }
    };
    let shown_run = run(&old);
    if shown_run == run(&new) && shown_run.iter().all(|p| !differing.contains(p)) {
        return Still::Taken;
    }
    Still::Waiting {
        rows: count(differing.len()).max(1),
    }
}

pub(crate) fn count(rows: usize) -> u32 {
    u32::try_from(rows).unwrap_or(u32::MAX)
}

/// The rows of `newest` that `shown` lacks.
pub(crate) fn added<M: Clone>(shown: &Node<M>, newest: &Node<M>) -> BTreeSet<Path> {
    let old: BTreeSet<Path> = rows(shown).into_iter().map(|(path, _)| path).collect();
    let new = rows(newest).into_iter().map(|(path, _)| path);
    new.filter(|path| !old.contains(path)).collect()
}

/// The rows that are added, removed, moved or drawn differently.
fn differing<'a, M: Clone>(
    old: &'a [(Path, Node<M>)],
    new: &'a [(Path, Node<M>)],
) -> BTreeSet<&'a Path> {
    let by = |rows: &'a [(Path, Node<M>)]| -> BTreeMap<&'a Path, &'a Node<M>> {
        rows.iter().map(|(p, row)| (p, row)).collect()
    };
    let (before, after) = (by(old), by(new));
    let in_old: Vec<&Path> = old.iter().map(|(p, _)| p).collect();
    let in_new: Vec<&Path> = new.iter().map(|(p, _)| p).collect();
    let steady: BTreeSet<&Path> = stays(&in_old, &in_new)
        .into_iter()
        .map(|i| in_new[i])
        .collect();
    before
        .keys()
        .chain(after.keys())
        .copied()
        .filter(|path| match (before.get(path), after.get(path)) {
            (Some(a), Some(b)) => !(steady.contains(path) && drawn_alike(a, b)),
            _ => true,
        })
        .collect()
}

/// Painting `b` over `a` patches nothing: they draw the same. A lazy part that kept its hash is not drawn to see it, also
/// where an element that only holds it stands around it, as a list's `li` does.
fn drawn_alike<M: Clone>(a: &Node<M>, b: &Node<M>) -> bool {
    let kept = match (a, b) {
        (Node::Lazy(a), Node::Lazy(b)) => a.hash == b.hash,
        (Node::Element(a), Node::Element(b)) => match (&a.kids, &b.kids) {
            (Kids::Plain(x), Kids::Plain(y)) => {
                (a.tag, &a.attrs) == (b.tag, &b.attrs)
                    && a.on.is_empty()
                    && b.on.is_empty()
                    && x.len() == y.len()
                    && x.iter().zip(y).all(|(x, y)| drawn_alike(x, y))
            }
            _ => false,
        },
        _ => false,
    };
    kept || Painter::start(a.clone()).0.paint(b.clone()).is_empty()
}

/// Every row of a view that is in no other row, in document order.
fn rows<M: Clone>(view: &Node<M>) -> Vec<(Path, Node<M>)> {
    let mut out = Vec::new();
    collect(view, &mut Vec::new(), &mut out);
    out
}

fn collect<M: Clone>(node: &Node<M>, at: &mut Path, out: &mut Vec<(Path, Node<M>)>) {
    match node {
        Node::Lazy(lazy) => collect(&lazy.draw(), at, out),
        Node::Element(element) => match &element.kids {
            Kids::Plain(kids) => kids.iter().for_each(|kid| collect(kid, at, out)),
            Kids::Keyed(keying, run) => {
                for (key, kid) in &run.0 {
                    at.push(key.clone());
                    match keying {
                        Keying::Rows => out.push((at.clone(), kid.clone())),
                        Keying::Named => collect(kid, at, out),
                    }
                    at.pop();
                }
            }
        },
        Node::Text(..) | Node::Foreign(..) | Node::Block(..) => {}
    }
}
