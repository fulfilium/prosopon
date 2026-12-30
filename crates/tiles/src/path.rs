//! A path: the pages you came through in one pane, side by side, and what a link does to it.

use serde::{Deserialize, Serialize};

use super::panes::{Axis, End, Flat, Panes};
use super::place::{Place, Span};
use super::policy::Beside;
use super::tree::Fresh;

/// One page, or a row of them with one in focus, in the order you came through them. As many are
/// drawn as fit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Path<T> {
    One(T),
    Row(Panes<T>),
}

/// The axis the pages of every path stand along.
pub(crate) const RUNS: Axis = Axis::Across;

impl<T> Path<T> {
    /// In order.
    pub fn pages(&self) -> Vec<&T> {
        match self {
            Path::One(page) => vec![page],
            Path::Row(row) => row.panes().collect(),
        }
    }

    pub fn focused(&self) -> &T {
        match self {
            Path::One(page) => page,
            Path::Row(row) => &row.focus,
        }
    }

    /// The page the others were opened from; the pane shows the application it belongs to.
    pub fn first(&self) -> &T {
        match self {
            Path::One(page) => page,
            Path::Row(row) => row.first(),
        }
    }

    pub(crate) fn last(&self) -> &T {
        match self {
            Path::One(page) => page,
            Path::Row(row) => row.last(),
        }
    }

    /// In order, one between each two pages.
    pub(crate) fn lines(&self) -> impl Iterator<Item = Place> {
        let row = match self {
            Path::One(_) => None,
            Path::Row(row) => Some(row),
        };
        row.into_iter().flat_map(Panes::lines)
    }

    pub fn map<'a, U>(&'a self, f: &impl Fn(&'a T) -> U) -> Path<U> {
        match self {
            Path::One(page) => Path::One(f(page)),
            Path::Row(row) => Path::Row(row.map(f)),
        }
    }

    pub(crate) fn flat(self) -> Flat<T> {
        match self {
            Path::One(first) => Flat {
                first,
                rest: Vec::new(),
                at: 0,
            },
            Path::Row(row) => row.flat(),
        }
    }

    pub(crate) fn relined(self, f: &impl Fn(Place) -> Place) -> Path<T> {
        let mut flat = self.flat();
        for (line, _) in &mut flat.rest {
            *line = f(*line);
        }
        flat.path()
    }

    /// Focused on page `k`, or on the last where there are fewer.
    pub(crate) fn focus(self, k: usize) -> Path<T> {
        let mut flat = self.flat();
        flat.at = k;
        flat.path()
    }

    /// With `new` where the page in focus was; every line stays.
    pub(crate) fn replaced(self, new: T) -> Path<T> {
        let flat = self.flat();
        let at = flat.at;
        flat.on(at, |_| new).path()
    }

    /// Without the page in focus, whose room and focus pass to the page before it. The first page
    /// stays, so a path keeps its application.
    pub(crate) fn closed(self) -> Path<T> {
        let mut flat = self.flat();
        if flat.at > 0 {
            flat.remove(flat.at);
        }
        flat.path()
    }

    /// With `new` right after the page in focus, and in focus. `rule` says what becomes of the
    /// pages after it. In a path of `most` pages, two or more, `new` takes the place of the next
    /// page, or of the one in focus at the end; so the first page stays. `span` is the pane's part of
    /// the whole, and `line` puts the new line, where there is one.
    pub(crate) fn linked(
        self,
        new: T,
        (rule, most): (Beside, usize),
        span: Span,
        line: &impl Fn(Fresh<'_, T>) -> Place,
    ) -> Path<T> {
        let room = match &self {
            Path::One(_) => span,
            Path::Row(row) => row.room(span),
        };
        let place = room.clamp(line(Fresh {
            axis: RUNS,
            before: self.focused(),
            after: &new,
            span: room,
        }));
        let mut flat = self.flat();
        let (at, next) = (flat.at, flat.at + 1);
        match (rule, flat.len() - next) {
            (Beside::Replace, 1..) => {
                // Each that closes gives its room to the one before it, so the first of them has
                // it all when the page takes its place.
                while flat.remove(next + 1).is_some() {}
                flat = flat.on(next, |_| new);
                flat.at = next;
            }
            (Beside::Replace | Beside::Insert, _) if flat.len() < most => {
                flat.insert(next, new, place, End::After);
                flat.at = next;
            }
            (Beside::Replace | Beside::Insert, after) => {
                flat.at = if after > 0 { next } else { at };
                let place = flat.at;
                flat = flat.on(place, |_| new);
            }
        }
        flat.path()
    }
}
