//! A row: panes, and between each two of them a line.

use super::place::{Place, Span};

/// `Across`: side by side. `Down`: one above the other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Axis {
    Across,
    Down,
}

impl Axis {
    pub(crate) fn other(self) -> Axis {
        match self {
            Axis::Across => Axis::Down,
            Axis::Down => Axis::Across,
        }
    }
}

/// Two panes or more, a line between each two, one pane in focus. A row of one pane, a line that no
/// two panes stand beside and a focus that names no pane cannot be written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Panes<L> {
    pub focus: Pane<L>,
    pub sides: Sides<L>,
}

/// Where the panes stand that are not in focus.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Sides<L> {
    Before(Side<L>),
    After(Side<L>),
    Both(Side<L>, Side<L>),
}

/// The panes on one side of the focused one, nearest first, each with the line on its side of the
/// pane before it in this list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Side<L> {
    pub near: (Place, Pane<L>),
    pub far: Vec<(Place, Pane<L>)>,
}

/// A leaf, or a row that runs across the row it is in: a row across holds rows down, and those hold
/// rows across, so an axis is written for the outermost row alone (`Tree`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pane<L> {
    Leaf(L),
    Cross(Box<Panes<L>>),
}

/// A row in its order, which the changes work on: `rest` holds each later pane with the line before
/// it, and `at` is the focused one. It may hold one pane, which `Flat::pane` answers as itself.
pub(crate) struct Flat<L> {
    pub first: Pane<L>,
    pub rest: Vec<(Place, Pane<L>)>,
    pub at: usize,
}

/// What stands where a pane was taken from: a pane, or a row that runs as the row around it does,
/// whose panes and lines join that row.
pub(crate) enum Left<L> {
    Pane(Pane<L>),
    Joins(Panes<L>),
}

impl<L> Panes<L> {
    /// `first`, `second` and `rest` in order, each after the first with the line before it, focused
    /// on pane `at`, or on the last if `at` is past the end.
    pub fn new(
        first: Pane<L>,
        second: (Place, Pane<L>),
        rest: Vec<(Place, Pane<L>)>,
        at: usize,
    ) -> Panes<L> {
        if at == 0 {
            let sides = Sides::After(Side {
                near: second,
                far: rest,
            });
            return Panes {
                focus: first,
                sides,
            };
        }
        let mut before = Side {
            near: (second.0, first),
            far: Vec::new(),
        };
        let mut focus = second.1;
        let mut rest = rest.into_iter();
        for (line, pane) in rest.by_ref().take(at - 1) {
            before = Side {
                near: (line, std::mem::replace(&mut focus, pane)),
                far: before.list(),
            };
        }
        let sides = match rest.next() {
            None => Sides::Before(before),
            Some(near) => Sides::Both(
                before,
                Side {
                    near,
                    far: rest.collect(),
                },
            ),
        };
        Panes { focus, sides }
    }

    fn before(&self) -> Option<&Side<L>> {
        match &self.sides {
            Sides::Before(s) | Sides::Both(s, _) => Some(s),
            Sides::After(_) => None,
        }
    }

    fn after(&self) -> Option<&Side<L>> {
        match &self.sides {
            Sides::After(s) | Sides::Both(_, s) => Some(s),
            Sides::Before(_) => None,
        }
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.index() + 1 + self.after().map_or(0, Side::len)
    }

    /// Never true: a row has two panes or more.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        false
    }

    /// The focused pane's place among the panes.
    #[must_use]
    pub fn index(&self) -> usize {
        self.before().map_or(0, Side::len)
    }

    /// In order.
    pub fn panes(&self) -> impl Iterator<Item = &Pane<L>> {
        let before = self.before().into_iter().flat_map(|s| s.iter().rev());
        let after = self.after().into_iter().flat_map(Side::iter);
        before
            .map(|(_, p)| p)
            .chain(std::iter::once(&self.focus))
            .chain(after.map(|(_, p)| p))
    }

    /// In order, one fewer than the panes: line `i` stands between pane `i` and the next.
    pub fn lines(&self) -> impl Iterator<Item = Place> {
        let before = self.before().into_iter().flat_map(|s| s.iter().rev());
        let after = self.after().into_iter().flat_map(Side::iter);
        before.chain(after).map(|(l, _)| *l)
    }

    pub(crate) fn last(&self) -> &Pane<L> {
        self.after().map_or(&self.focus, |s| {
            s.far.last().map_or(&s.near.1, |(_, pane)| pane)
        })
    }

    pub(crate) fn map<'a, M>(&'a self, f: &impl Fn(&'a L) -> M) -> Panes<M> {
        let side = |s: &'a Side<L>| Side {
            near: (s.near.0, s.near.1.map(f)),
            far: s.far.iter().map(|(l, p)| (*l, p.map(f))).collect(),
        };
        Panes {
            focus: self.focus.map(f),
            sides: match &self.sides {
                Sides::Before(b) => Sides::Before(side(b)),
                Sides::After(a) => Sides::After(side(a)),
                Sides::Both(b, a) => Sides::Both(side(b), side(a)),
            },
        }
    }

    pub(crate) fn flat(self) -> Flat<L> {
        let at = self.index();
        let (before, after) = match self.sides {
            Sides::Before(b) => (Some(b), None),
            Sides::After(a) => (None, Some(a)),
            Sides::Both(b, a) => (Some(b), Some(a)),
        };
        let mut first = self.focus;
        let mut rest = after.map_or_else(Vec::new, Side::list);
        for (line, pane) in before.map_or_else(Vec::new, Side::list) {
            rest.insert(0, (line, std::mem::replace(&mut first, pane)));
        }
        Flat { first, rest, at }
    }
}

impl<L> Side<L> {
    fn len(&self) -> usize {
        1 + self.far.len()
    }

    fn iter(&self) -> impl DoubleEndedIterator<Item = &(Place, Pane<L>)> {
        std::iter::once(&self.near).chain(&self.far)
    }

    fn list(self) -> Vec<(Place, Pane<L>)> {
        let mut list = self.far;
        list.insert(0, self.near);
        list
    }
}

impl<L> Pane<L> {
    pub(crate) fn map<'a, M>(&'a self, f: &impl Fn(&'a L) -> M) -> Pane<M> {
        match self {
            Pane::Leaf(l) => Pane::Leaf(f(l)),
            Pane::Cross(row) => Pane::Cross(Box::new(row.map(f))),
        }
    }

    pub(crate) fn collect<'a>(&'a self, out: &mut Vec<&'a L>) {
        match self {
            Pane::Leaf(l) => out.push(l),
            Pane::Cross(row) => row.panes().for_each(|p| p.collect(out)),
        }
    }

    /// The leaves in order.
    #[must_use]
    pub fn leaves(&self) -> Vec<&L> {
        let mut out = Vec::new();
        self.collect(&mut out);
        out
    }

    /// The leaf the focus path through this pane ends at.
    #[must_use]
    pub fn focused(&self) -> &L {
        match self {
            Pane::Leaf(l) => l,
            Pane::Cross(row) => row.focus.focused(),
        }
    }

    /// The first leaf in order, which stands after the line before this pane.
    pub(crate) fn first(&self) -> &L {
        match self {
            Pane::Leaf(l) => l,
            Pane::Cross(row) => row.panes().next().unwrap_or(&row.focus).first(),
        }
    }

    /// The last leaf in order, which stands before the line after this pane.
    pub(crate) fn last(&self) -> &L {
        match self {
            Pane::Leaf(l) => l,
            Pane::Cross(row) => row.last().last(),
        }
    }

    /// What `span`, which this pane has along `axis`, has on `side` of every line that runs as
    /// `axis` does in the pane; the pane stands in a row along `axis`.
    pub(crate) fn clear(&self, axis: Axis, span: Span, side: End) -> Span {
        fn within<L>(pane: &Pane<L>, own: Axis, axis: Axis, side: End, span: Span) -> Span {
            let Pane::Cross(row) = pane else { return span };
            let cut = |span: Span, line: Place| match side {
                End::After => Span {
                    from: span.from.max(line),
                    ..span
                },
                End::Before => Span {
                    to: span.to.min(line),
                    ..span
                },
            };
            let lines = row.lines().filter(|_| own == axis);
            let span = lines.fold(span, cut);
            row.panes()
                .fold(span, |s, p| within(p, own.other(), axis, side, s))
        }
        within(self, axis.other(), axis, side, span)
    }

    /// The lines that run as `axis` does, in the rows of this pane whose outermost runs along
    /// `own`, each made by `f`.
    pub(crate) fn relined(self, own: Axis, axis: Axis, f: &impl Fn(Place) -> Place) -> Pane<L> {
        match self {
            Pane::Leaf(l) => Pane::Leaf(l),
            Pane::Cross(row) => {
                let pane = |p: Pane<L>| p.relined(own.other(), axis, f);
                let line = |l| if own == axis { f(l) } else { l };
                let Flat { first, rest, at } = row.flat();
                Flat {
                    first: pane(first),
                    rest: rest.into_iter().map(|(l, p)| (line(l), pane(p))).collect(),
                    at,
                }
                .pane()
            }
        }
    }
}

impl<L> Flat<L> {
    /// The row of these panes, or the one pane there is.
    pub(crate) fn pane(self) -> Pane<L> {
        let mut rest = self.rest.into_iter();
        match rest.next() {
            None => self.first,
            Some(second) => Pane::Cross(Box::new(Panes::new(
                self.first,
                second,
                rest.collect(),
                self.at,
            ))),
        }
    }

    /// What stands in the row around this one, once a pane of this one was removed.
    pub(crate) fn left(self) -> Left<L> {
        let alone = self.rest.is_empty();
        match self.pane() {
            Pane::Cross(row) if alone => Left::Joins(*row),
            pane => Left::Pane(pane),
        }
    }

    pub(crate) fn len(&self) -> usize {
        1 + self.rest.len()
    }

    /// The part of `whole` that pane `k` has.
    pub(crate) fn span(&self, k: usize, whole: Span) -> Span {
        let line = |i: usize| self.rest.get(i).map(|(l, _)| *l);
        Span {
            from: k.checked_sub(1).and_then(line).unwrap_or(whole.from),
            to: line(k).unwrap_or(whole.to),
        }
    }

    pub(crate) fn get(&self, k: usize) -> Option<&Pane<L>> {
        match k.checked_sub(1) {
            None => Some(&self.first),
            Some(i) => self.rest.get(i).map(|(_, p)| p),
        }
    }

    /// `new` as pane `k`, and `line` the line between it and the pane that `side` names it from:
    /// `After` the pane before it, `Before` the pane that stood at `k`. The focus stays.
    pub(crate) fn insert(&mut self, k: usize, new: Pane<L>, line: Place, side: End) {
        match (side, k.checked_sub(1)) {
            (End::Before | End::After, None) => {
                let old = std::mem::replace(&mut self.first, new);
                self.rest.insert(0, (line, old));
            }
            (End::After, Some(i)) => self.rest.insert(i.min(self.rest.len()), (line, new)),
            (End::Before, Some(i)) => {
                if let Some((_, there)) = self.rest.get_mut(i) {
                    let old = std::mem::replace(there, new);
                    self.rest.insert(i + 1, (line, old));
                }
            }
        }
        if self.at >= k {
            self.at += 1;
        }
    }

    /// Without pane `k`: the pane before it takes its room, so the line before it goes; the first
    /// pane's room goes to the one after it. The focus passes the same way. `None`, and nothing
    /// changes, where it is the only pane.
    pub(crate) fn remove(&mut self, k: usize) -> Option<Pane<L>> {
        if k >= self.len() || self.rest.is_empty() {
            return None;
        }
        let gone = match k.checked_sub(1) {
            Some(i) => self.rest.remove(i).1,
            None => std::mem::replace(&mut self.first, self.rest.remove(0).1),
        };
        if self.at > k || (self.at == k && k > 0) {
            self.at -= 1;
        }
        Some(gone)
    }

    /// With panes `k` and `k + 1` made by `f` from the two; a focus on one goes to the other.
    pub(crate) fn swap(
        self,
        k: usize,
        f: impl FnOnce(Pane<L>, Pane<L>) -> (Pane<L>, Pane<L>),
    ) -> Flat<L> {
        let Flat { first, rest, at } = self;
        let mut later = rest.into_iter();
        let mut rest: Vec<_> = later.by_ref().take(k.saturating_sub(1)).collect();
        let place = if k == 0 { None } else { later.next() };
        let (first, rest) = match (place, later.next()) {
            (None, Some((line, b))) if k == 0 => {
                let (a, b) = f(first, b);
                rest.push((line, b));
                (a, rest)
            }
            (Some((before, a)), Some((line, b))) => {
                let (a, b) = f(a, b);
                rest.extend([(before, a), (line, b)]);
                (first, rest)
            }
            (a, b) => {
                rest.extend(a.into_iter().chain(b));
                return Flat { first, rest, at };
            }
        };
        let at = match at {
            at if at == k => k + 1,
            at if at == k + 1 => k,
            at => at,
        };
        Flat {
            first,
            rest: rest.into_iter().chain(later).collect(),
            at,
        }
    }

    /// With pane `k` made by `f` from itself.
    pub(crate) fn on(self, k: usize, f: impl FnOnce(Pane<L>) -> Pane<L>) -> Flat<L> {
        self.reduce(k, |pane| Left::Pane(f(pane)))
    }

    /// With what `f` leaves of pane `k` in its place.
    pub(crate) fn reduce(self, k: usize, f: impl FnOnce(Pane<L>) -> Left<L>) -> Flat<L> {
        let Flat { first, rest, at } = self;
        let left = |pane| match f(pane) {
            Left::Pane(pane) => Flat {
                first: pane,
                rest: Vec::new(),
                at: 0,
            },
            Left::Joins(row) => row.flat(),
        };
        let mut later = rest.into_iter();
        let (first, mut rest, here) = match k.checked_sub(1) {
            None => {
                let new = left(first);
                (new.first, new.rest, new.at)
            }
            Some(before) => {
                let mut rest: Vec<_> = later.by_ref().take(before).collect();
                let Some((line, pane)) = later.next() else {
                    return Flat { first, rest, at };
                };
                let new = left(pane);
                rest.push((line, new.first));
                rest.extend(new.rest);
                (first, rest, new.at)
            }
        };
        let more = rest.len() - k;
        rest.extend(later);
        let at = match at {
            at if at == k => k + here,
            at if at > k => at + more,
            at => at,
        };
        Flat { first, rest, at }
    }
}

/// A side of a pane.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum End {
    Before,
    After,
}
