//! The law "a reading never moves the page": a reading is taken at once only when it leaves the window, the
//! rows the person can see, as it was. Otherwise it waits, and is counted in rows. A move of the address is no reading:
//! the person followed a link, went back or typed, so it is theirs ([`ReadAt::Own`](crate::ReadAt::Own)) and never waits.
//!
//! A row is an item of a list ([`Keying::Rows`]) and its subtree, named by the keys from the root down to it, so a
//! row of one list is not the row of another that happens to use the same key. A row inside a row is part of what
//! the outer row draws, and nothing asks about it by itself: it is in view only where the outer one is. The parts of
//! a layout ([`Keying::Named`]) are not rows: what comes between a list's last row and the box under it moves no
//! row. The window is the rows that intersect the viewport, in document order, and the painter names them from the
//! ids the browser reports ([`Painter::window`](crate::Painter::window)).
//!
//! The window is kept when each of its rows is in the new view, in the same order, with the same rows between them,
//! each drawing exactly what it drew. Rows after the last may come, go, grow or move. So may the last itself while it is
//! being written, which it says with [`Attr::Unfinished`]: it grows at its end and moves no other row in view, and its
//! reader waits for the rest of it. The reading that ends it is one of these. So may rows before the place where
//! the window begins: the browser's scroll anchoring makes up for them, because its anchor is the first thing in view.
//! That is a heading while one is in view above the rows, and a page that stands at its start has no anchor, so there a
//! row that comes in front of the rows in view would move them, and waits.
//!
//! What waits is lists. The rest of the page, such as a line at its foot, is of the model now in any case ([`hold`]).
//! So is a row that an answer to a write of the person's rewrote, as that answer left it
//! ([`Runtime::hear`](crate::Runtime::hear)).

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use crate::node::{Attr, Keying, Kids, Node, Run};
use crate::paint::{alike, stays};

/// The keys from the root down to a row that is in no other row.
pub type Path = Vec<String>;

/// The rows in view, in document order, and the place of the first thing in view, which the browser keeps where it is
/// while the page is scrolled. A page that stands at its start keeps nothing: the place is then the root.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Window {
    pub(crate) from: Place,
    pub(crate) rows: Vec<Path>,
}

/// The way from the root down to a node, as the painter keeps nodes from one view to the next.
pub(crate) type Place = Vec<Turn>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Turn {
    Nth(usize),
    Key(String),
}

impl Window {
    #[must_use]
    pub fn paths(&self) -> &[Path] {
        &self.rows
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
    if window.rows.is_empty() {
        return Still::Taken;
    }
    let (old, new) = (rows(shown), rows(newest));
    let (before, after) = (by_path(&old), by_path(&new));
    let in_old: Vec<&Path> = old.iter().map(|(p, _)| p).collect();
    let in_new: Vec<&Path> = new.iter().map(|(p, _)| p).collect();
    let steady: BTreeSet<&Path> = stays(&in_old, &in_new)
        .into_iter()
        .map(|i| in_new[i])
        .collect();
    // Whether the row is in both views, stays where it is, and draws the same.
    let same = |path: &Path| match (before.get(path), after.get(path)) {
        (Some(a), Some(b)) => steady.contains(path) && alike(a, b),
        _ => false,
    };

    let seen: Vec<&Path> = window
        .rows
        .iter()
        .filter(|p| before.contains_key(p))
        .collect();
    // The first thing may be gone since the browser reported it: by a step of the person's own, or because it is in no list.
    let from: &[Turn] = match rows_before(shown, &window.from) {
        Some(_) => &window.from,
        None => &[],
    };
    // A viewport shows every row from where it begins to the last window row, whichever of them the report names. A row
    // that stays at the head of the box is in view before the first thing that scrolls.
    let run = |view: &Node<M>, rows: &[(Path, &Node<M>)]| -> Vec<Path> {
        let at = |p: Option<&&Path>| p.and_then(|p| rows.iter().position(|(q, _)| q == *p));
        match (rows_before(view, from), at(seen.first()), at(seen.last())) {
            (Some(from), Some(first), Some(to)) if first <= to => rows[from.min(first)..=to]
                .iter()
                .map(|(p, _)| p.clone())
                .collect(),
            _ => Vec::new(),
        }
    };
    let shown_run = run(shown, &old);
    let kept = shown_run.split_last().is_none_or(|(last, above)| {
        let grows = steady.contains(last) && before.get(last).is_some_and(|row| written(row));
        above.iter().all(same) && (grows || same(last))
    });
    if shown_run == run(newest, &new) && kept {
        return Still::Taken;
    }
    // Only a reading that waits is counted, so only then is every row compared.
    let paths: BTreeSet<&Path> = before.keys().chain(after.keys()).copied().collect();
    let differing = paths.into_iter().filter(|path| !same(path)).count();
    Still::Waiting {
        rows: count(differing).max(1),
    }
}

/// `newest` with the lists of `older` in the place of its own: what a page shows whose rows wait. A list stands for
/// another where the same way leads to it, as for the painter. Where the two views do not have the same lists in an
/// element, that element is the older one whole, so the rows are the older view's in any case.
pub(crate) fn hold<M: Clone>(older: &Node<M>, newest: &Node<M>) -> Node<M> {
    if !has_list(older) && !has_list(newest) {
        return newest.clone();
    }
    if is_list(older) {
        return older.clone();
    }
    let (was, now) = match (older, newest) {
        (Node::Lazy(lazy), _) => return hold(lazy.drawn(), newest),
        (_, Node::Lazy(lazy)) => return hold(older, lazy.drawn()),
        (Node::Element(was), Node::Element(now))
            if was.tag == now.tag && same_lists(&was.kids, &now.kids) =>
        {
            (was, now)
        }
        (Node::Text(..) | Node::Element(_) | Node::Foreign(..) | Node::Block(..), _) => {
            return older.clone();
        }
    };
    let mut held = was.kids.nodes().filter(|kid| has_list(kid));
    let mut element = now.clone();
    element.kids = element.kids.map(|kid| {
        let was = if has_list(&kid) { held.next() } else { None };
        match was {
            Some(was) => hold(was, &kid),
            None => kid,
        }
    });
    Node::Element(element)
}

/// The rows that stand in both views and draw something else in `now`.
pub(crate) fn rewritten<M: Clone>(was: &Node<M>, now: &Node<M>) -> BTreeSet<Path> {
    let now = rows(now);
    let now = by_path(&now);
    let differs = |(path, row): &(Path, &Node<M>)| now.get(path).is_some_and(|to| !alike(row, to));
    let was = rows(was).into_iter().filter(differs);
    was.map(|(path, _)| path).collect()
}

/// Rows as they read when an answer to a write of the person's rewrote them: what a page draws of them while it waits.
pub(crate) type Kept<M> = BTreeMap<Path, Node<M>>;

/// Keeps each row of `anew` as `newest` draws it. A row that `newest` lacks is kept no longer.
pub(crate) fn keep<M: Clone>(kept: &mut Kept<M>, newest: &Node<M>, anew: &BTreeSet<Path>) {
    if anew.is_empty() {
        return;
    }
    let newest = rows(newest);
    let newest = by_path(&newest);
    for path in anew {
        match newest.get(path) {
            Some(&row) => kept.insert(path.clone(), row.clone()),
            None => kept.remove(path),
        };
    }
}

/// `older` with each row that is in `kept` as it is kept, in the place where `older` has it.
pub(crate) fn retold<'a, M: Clone>(older: &'a Node<M>, kept: &Kept<M>) -> Cow<'a, Node<M>> {
    if kept.is_empty() {
        return Cow::Borrowed(older);
    }
    Cow::Owned(retell(older, kept, &mut Vec::new()))
}

fn retell<M: Clone>(node: &Node<M>, told: &Kept<M>, at: &mut Path) -> Node<M> {
    if !has_list(node) {
        return node.clone();
    }
    match node {
        Node::Lazy(lazy) => retell(lazy.drawn(), told, at),
        Node::Element(element) => {
            let mut element = element.clone();
            element.kids = match element.kids {
                Kids::Plain(kids) => {
                    Kids::Plain(kids.iter().map(|kid| retell(kid, told, at)).collect())
                }
                Kids::Keyed(keying, mut run) => {
                    for (key, kid) in &mut run.0 {
                        at.push(key.clone());
                        match keying {
                            Keying::Rows => {
                                if let Some(row) = told.get(at) {
                                    *kid = row.clone();
                                }
                            }
                            Keying::Named => *kid = retell(kid, told, at),
                        }
                        at.pop();
                    }
                    Kids::Keyed(keying, run)
                }
            };
            Node::Element(element)
        }
        Node::Text(..) | Node::Foreign(..) | Node::Block(..) => node.clone(),
    }
}

/// The two views of one model around a message.
pub(crate) struct Around<'v, M> {
    pub(crate) before: &'v Node<M>,
    pub(crate) after: &'v Node<M>,
}

/// Whether a page of the older model lacks what a message did to the rows of the newest. It does where the message left
/// the older rows as they were, unless the two views now have the same rows. Where the older model took a part, a row
/// that the message brought is not on the page, one that it took away still is, or one that it changed is there as before.
pub(crate) fn withheld<M: Clone>(newest: &Around<M>, older: &Around<M>) -> bool {
    let views = [newest.before, newest.after, older.before, older.after].map(rows);
    let [was, now, had, page] = &views;
    if same_rows(was, now) || same_rows(page, now) {
        return false;
    }
    if same_rows(had, page) {
        return true;
    }
    let [was, now, had, page] = views.each_ref().map(|view| by_path(view));
    was.keys().chain(now.keys()).any(
        |path| match (was.get(path), now.get(path), page.get(path)) {
            (None, Some(_), None) | (Some(_), None, Some(_)) => true,
            (was, Some(now), Some(page)) => {
                !was.is_some_and(|was| alike(was, now))
                    && !alike(now, page)
                    && had.get(path).is_some_and(|had| alike(had, page))
            }
            (Some(_), _, None) | (None, None, _) => false,
        },
    )
}

/// Whether two views have the same rows in the same order, each drawing the same.
fn same_rows<M: Clone>(a: &[(Path, &Node<M>)], b: &[(Path, &Node<M>)]) -> bool {
    a.len() == b.len()
        && std::iter::zip(a, b).all(|((at, row), (to, other))| at == to && alike(row, other))
}

fn is_list<M>(node: &Node<M>) -> bool {
    match node {
        Node::Lazy(lazy) => is_list(lazy.drawn()),
        Node::Element(element) => matches!(element.kids, Kids::Keyed(Keying::Rows, _)),
        Node::Text(..) | Node::Foreign(..) | Node::Block(..) => false,
    }
}

/// Whether a list is in `node`, also one with no row.
fn has_list<M>(node: &Node<M>) -> bool {
    match node {
        Node::Lazy(lazy) => has_list(lazy.drawn()),
        Node::Element(element) => is_list(node) || element.kids.nodes().any(has_list),
        Node::Text(..) | Node::Foreign(..) | Node::Block(..) => false,
    }
}

/// Whether the parts of two layouts that hold lists are the same ones, in the same order.
fn same_lists<M>(older: &Kids<M>, newest: &Kids<M>) -> bool {
    fn names<M>(run: &Run<Node<M>>) -> Vec<&str> {
        let held = run.0.iter().filter(|(_, kid)| has_list(kid));
        held.map(|(name, _)| name.as_str()).collect()
    }
    let count = |kids: &[Node<M>]| kids.iter().filter(|kid| has_list(kid)).count();
    match (older, newest) {
        (Kids::Plain(a), Kids::Plain(b)) => count(a) == count(b),
        (Kids::Keyed(Keying::Named, a), Kids::Keyed(Keying::Named, b)) => names(a) == names(b),
        (Kids::Keyed(..), _) | (_, Kids::Keyed(..)) => false,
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

fn by_path<'r, 'v, M>(rows: &'r [(Path, &'v Node<M>)]) -> BTreeMap<&'r Path, &'v Node<M>> {
    rows.iter().map(|(path, row)| (path, *row)).collect()
}

/// Whether a row, or a part of it, says that it is still being written.
fn written<M>(row: &Node<M>) -> bool {
    match row {
        Node::Lazy(lazy) => written(lazy.drawn()),
        Node::Element(element) => {
            element
                .attrs
                .iter()
                .any(|(attr, value)| *attr == Attr::Unfinished && value == "true")
                || element.kids.nodes().any(written)
        }
        Node::Text(..) | Node::Foreign(..) | Node::Block(..) => false,
    }
}

/// Every row of a view that is in no other row, in document order.
fn rows<M>(view: &Node<M>) -> Vec<(Path, &Node<M>)> {
    let mut out = Vec::new();
    collect(view, &mut Vec::new(), &mut out);
    out
}

/// How many rows a view has before `place`, or none where it has no such place.
fn rows_before<M: Clone>(view: &Node<M>, place: &[Turn]) -> Option<usize> {
    let Some((turn, rest)) = place.split_first() else {
        return Some(0);
    };
    if let Node::Lazy(lazy) = view {
        return rows_before(lazy.drawn(), place);
    }
    let Node::Element(element) = view else {
        return None;
    };
    let (before, kid) = match (&element.kids, turn) {
        (Kids::Plain(kids), Turn::Nth(nth)) => {
            let before = kids.iter().take(*nth).map(|kid| rows(kid).len()).sum();
            (before, kids.get(*nth)?)
        }
        (Kids::Keyed(keying, run), Turn::Key(key)) => {
            let nth = run.0.iter().position(|(k, _)| k == key)?;
            match keying {
                Keying::Rows => return Some(nth),
                Keying::Named => {
                    let before = run.0.iter().take(nth).map(|(_, kid)| rows(kid).len());
                    (before.sum::<usize>(), &run.0[nth].1)
                }
            }
        }
        (Kids::Plain(_), Turn::Key(_)) | (Kids::Keyed(..), Turn::Nth(_)) => return None,
    };
    Some(before + rows_before(kid, rest)?)
}

fn collect<'a, M>(node: &'a Node<M>, at: &mut Path, out: &mut Vec<(Path, &'a Node<M>)>) {
    match node {
        Node::Lazy(lazy) => collect(lazy.drawn(), at, out),
        Node::Element(element) => match &element.kids {
            Kids::Plain(kids) => kids.iter().for_each(|kid| collect(kid, at, out)),
            Kids::Keyed(keying, run) => {
                for (key, kid) in &run.0 {
                    at.push(key.clone());
                    match keying {
                        Keying::Rows => out.push((at.clone(), kid)),
                        Keying::Named => collect(kid, at, out),
                    }
                    at.pop();
                }
            }
        },
        Node::Text(..) | Node::Foreign(..) | Node::Block(..) => {}
    }
}
