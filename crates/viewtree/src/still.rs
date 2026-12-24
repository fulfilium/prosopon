//! The law "a reading never moves the page": a reading is taken at once only when it leaves the window, the
//! rows the person can see, as it was. Otherwise it waits, and is counted in rows.
//!
//! A row is an item of a list ([`Keying::Rows`]) and its subtree, named by the keys from the root down to it, so a
//! row of one list is not the row of another that happens to use the same key. The parts of a layout
//! ([`Keying::Named`]) are not rows: what comes between a list's last row and the box under it moves no row. The
//! window is the rows that intersect the viewport, in document order, and the painter names them from the ids the
//! browser reports ([`Painter::window`]).
//!
//! The window is kept when each of its rows is in the new view, in the same order, with the same rows between them,
//! each drawing exactly what it drew. Rows before the first or after the last may come, go, grow or move: the
//! browser's scroll anchoring holds the place, because the anchor is a window row and no window row changes.

use std::collections::{BTreeMap, BTreeSet};

use crate::node::{Keying, Kids, Node};
use crate::paint::{Painter, stays};

/// The keys from the root down to a row.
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
    /// differ, never counting a row inside a row that already differs; at least one.
    Waiting { rows: u32 },
}

/// Whether the newest view may replace the one shown while `window` is on the screen. Rows in `window`
/// that the shown view no longer holds are not on the screen, and are not asked about.
#[must_use]
pub fn still<M: Clone>(shown: &Node<M>, newest: &Node<M>, window: &Window) -> Still {
    let (old, new) = (rows(shown), rows(newest));
    let old_paths: Vec<&Path> = old.iter().map(|(p, _)| p).collect();
    let new_paths: Vec<&Path> = new.iter().map(|(p, _)| p).collect();
    let differing = differing(&old, &new);

    let seen: Vec<&Path> = window.0.iter().filter(|p| old_paths.contains(p)).collect();
    // A viewport shows every row from the first window row to the last, whichever of them the report names.
    let run = |paths: &[&Path]| -> Vec<Path> {
        let at = |p: Option<&&Path>| p.and_then(|p| paths.iter().position(|q| q == p));
        match (at(seen.first()), at(seen.last())) {
            (Some(from), Some(to)) if from <= to => {
                paths[from..=to].iter().map(|p| (*p).clone()).collect()
            }
            _ => Vec::new(),
        }
    };
    let shown_run = run(&old_paths);
    if shown_run == run(&new_paths) && shown_run.iter().all(|p| !differing.contains(p)) {
        return Still::Taken;
    }
    let outermost = differing
        .iter()
        .filter(|p| (1..p.len()).all(|n| !differing.contains(&p[..n])))
        .count();
    Still::Waiting {
        rows: u32::try_from(outermost).unwrap_or(u32::MAX).max(1),
    }
}

/// The rows that are added, removed, moved or drawn differently.
fn differing<M: Clone>(old: &[(Path, Node<M>)], new: &[(Path, Node<M>)]) -> BTreeSet<Path> {
    let by =
        |rows: &[(Path, Node<M>)]| -> BTreeMap<Path, Node<M>> { rows.iter().cloned().collect() };
    let (before, after) = (by(old), by(new));
    let order = |rows: &[(Path, Node<M>)], other: &BTreeMap<Path, Node<M>>| -> Vec<Path> {
        rows.iter()
            .map(|(p, _)| p.clone())
            .filter(|p| other.contains_key(p))
            .collect()
    };
    let (in_old, in_new) = (order(old, &after), order(new, &before));
    let steady: BTreeSet<&Path> = stays(&in_old, &in_new)
        .into_iter()
        .map(|i| &in_new[i])
        .collect();
    before
        .keys()
        .chain(after.keys())
        .filter(|path| match (before.get(*path), after.get(*path)) {
            (Some(a), Some(b)) => !(steady.contains(path) && drawn_alike(a.clone(), b.clone())),
            _ => true,
        })
        .cloned()
        .collect()
}

/// Painting `b` over `a` patches nothing: they draw the same.
fn drawn_alike<M: Clone>(a: Node<M>, b: Node<M>) -> bool {
    Painter::start(a).0.paint(b).is_empty()
}

/// Every row of a view, parents before kids, with lazy parts drawn.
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
                        Keying::Named => {}
                    }
                    collect(kid, at, out);
                    at.pop();
                }
            }
        },
        Node::Text(..) | Node::Foreign(..) | Node::Block(..) => {}
    }
}
