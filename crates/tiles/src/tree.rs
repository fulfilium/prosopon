//! A workspace's tree: a leaf, or a row of panes. A pane is named by its path: its place in the
//! outermost row, then in the row it holds, and so on; the empty path is the whole tree.

use super::panes::{Axis, End, Flat, Left, Pane, Panes};
use super::place::{Place, Span};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Tree<L> {
    Leaf(L),
    /// The outermost row and the axis it runs along; each row in it runs across the one it is in.
    Row(Axis, Panes<L>),
}

/// The part of the whole that a pane has, on each axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Area {
    across: Span,
    down: Span,
}

impl Area {
    pub(crate) const WHOLE: Area = Area {
        across: Span::WHOLE,
        down: Span::WHOLE,
    };

    pub(crate) fn along(self, axis: Axis) -> Span {
        match axis {
            Axis::Across => self.across,
            Axis::Down => self.down,
        }
    }

    pub(crate) fn with(self, axis: Axis, span: Span) -> Area {
        match axis {
            Axis::Across => Area {
                across: span,
                ..self
            },
            Axis::Down => Area { down: span, ..self },
        }
    }
}

/// A line that stands: after pane `after` of the row at `row`.
pub(crate) struct Line<'t, L> {
    pub row: Vec<usize>,
    pub after: usize,
    pub at: Place,
    /// What the line would be if it were new: the pane it would divide is the two beside it.
    pub fresh: Fresh<'t, L>,
}

/// A line that is new: the axis its row runs along, the last leaf before it, the first after it,
/// and the span of the pane it divides that no line of the same axis inside the pane crosses, so
/// that a line that opens moves none.
pub(crate) struct Fresh<'t, L> {
    pub axis: Axis,
    pub before: &'t L,
    pub after: &'t L,
    pub span: Span,
}

/// Where a pane goes: beside the one at `path`, on `side` of it along `axis`.
pub(crate) struct Spot<'p> {
    pub path: &'p [usize],
    pub axis: Axis,
    pub side: End,
}

impl<L> Tree<L> {
    /// The pane this tree is, and the axis its row runs along if it is one.
    fn pane(self) -> (Axis, Pane<L>) {
        match self {
            Tree::Leaf(l) => (Axis::Across, Pane::Leaf(l)),
            Tree::Row(axis, row) => (axis, Pane::Cross(Box::new(row))),
        }
    }

    pub(crate) fn of(axis: Axis, pane: Pane<L>) -> Tree<L> {
        match pane {
            Pane::Leaf(l) => Tree::Leaf(l),
            Pane::Cross(row) => Tree::Row(axis, *row),
        }
    }

    /// The tree with its pane made by `f`, which keeps the axis.
    pub(crate) fn on_pane(self, f: impl FnOnce(Axis, Pane<L>) -> Pane<L>) -> Tree<L> {
        let (axis, pane) = self.pane();
        Tree::of(axis, f(axis, pane))
    }

    pub fn map<'a, M>(&'a self, f: &impl Fn(&'a L) -> M) -> Tree<M> {
        match self {
            Tree::Leaf(l) => Tree::Leaf(f(l)),
            Tree::Row(axis, row) => Tree::Row(*axis, row.map(f)),
        }
    }

    /// The leaves in order.
    pub fn leaves(&self) -> Vec<&L> {
        match self {
            Tree::Leaf(l) => vec![l],
            Tree::Row(_, row) => row.panes().flat_map(Pane::leaves).collect(),
        }
    }

    /// The leaf the focus path through this tree ends at.
    pub fn focused(&self) -> &L {
        match self {
            Tree::Leaf(l) => l,
            Tree::Row(_, row) => row.focus.focused(),
        }
    }

    /// The last leaf, reached through the last pane of each row.
    pub(crate) fn end(&self) -> &L {
        match self {
            Tree::Leaf(l) => l,
            Tree::Row(_, row) => row.last().last(),
        }
    }

    /// The path of the first leaf that `is` holds of.
    pub(crate) fn path(&self, is: &impl Fn(&L) -> bool) -> Option<Vec<usize>> {
        fn within<L>(row: &Panes<L>, is: &impl Fn(&L) -> bool) -> Option<Vec<usize>> {
            row.panes().enumerate().find_map(|(k, pane)| {
                let mut path = match pane {
                    Pane::Leaf(l) => is(l).then(Vec::new),
                    Pane::Cross(row) => within(row, is),
                }?;
                path.insert(0, k);
                Some(path)
            })
        }
        match self {
            Tree::Leaf(l) => is(l).then(Vec::new),
            Tree::Row(_, row) => within(row, is),
        }
    }

    /// The path the focus takes.
    pub(crate) fn here(&self) -> Vec<usize> {
        let mut path = Vec::new();
        let mut at = match self {
            Tree::Leaf(_) => return path,
            Tree::Row(_, row) => row,
        };
        loop {
            path.push(at.index());
            match &at.focus {
                Pane::Leaf(_) => return path,
                Pane::Cross(row) => at = row,
            }
        }
    }

    /// The axis of the row the pane at `path` is in; across for the whole tree, which is in none.
    pub(crate) fn runs(&self, path: &[usize]) -> Axis {
        match self {
            Tree::Row(axis, _) if path.len() % 2 == 1 => *axis,
            Tree::Row(axis, _) if !path.is_empty() => axis.other(),
            Tree::Leaf(_) | Tree::Row(_, _) => Axis::Across,
        }
    }

    /// The tree focused on the pane at `path`, and in that pane where it was; a path that names no
    /// pane leaves the focus where it stops naming one.
    pub(crate) fn focus(self, path: &[usize]) -> Tree<L> {
        fn along<L>(pane: Pane<L>, path: &[usize]) -> Pane<L> {
            let (Pane::Cross(row), Some((&k, rest))) = (&pane, path.split_first()) else {
                return pane;
            };
            if k >= row.len() {
                return pane;
            }
            on_child(pane, k, |flat| flat.at = k, |child| along(child, rest))
        }
        self.on_pane(|_, pane| along(pane, path))
    }

    /// The tree with the pane at `path` replaced by the leaf `new`; every line stays.
    pub(crate) fn replace(self, path: &[usize], new: L) -> Tree<L> {
        fn at<L>(pane: Pane<L>, path: &[usize], new: L) -> Pane<L> {
            match path.split_first() {
                None => Pane::Leaf(new),
                Some((&k, rest)) => on_child(pane, k, |_| (), |child| at(child, rest, new)),
            }
        }
        self.on_pane(|_, pane| at(pane, path, new))
    }

    /// The panes of the row that holds the pane at `path`; none for the whole tree.
    pub(crate) fn siblings(&self, path: &[usize]) -> Vec<&Pane<L>> {
        let (Tree::Row(_, row), Some((_, above))) = (self, path.split_last()) else {
            return Vec::new();
        };
        let mut row = row;
        for &k in above {
            match row.panes().nth(k) {
                Some(Pane::Cross(c)) => row = c,
                Some(Pane::Leaf(_)) | None => return Vec::new(),
            }
        }
        row.panes().collect()
    }

    /// Every line, each row's before those of the rows in it.
    pub(crate) fn lines(&self) -> Vec<Line<'_, L>> {
        fn row<'t, L>(
            panes: &'t Panes<L>,
            axis: Axis,
            area: Area,
            path: &[usize],
            out: &mut Vec<Line<'t, L>>,
        ) {
            let whole = area.along(axis);
            let places: Vec<Place> = panes.lines().collect();
            let children: Vec<&Pane<L>> = panes.panes().collect();
            let from = |k: usize| k.checked_sub(1).map_or(whole.from, |i| places[i]);
            let to = |k: usize| places.get(k).copied().unwrap_or(whole.to);
            for (k, (two, &at)) in children.windows(2).zip(&places).enumerate() {
                let both = Span {
                    from: from(k),
                    to: to(k + 1),
                };
                out.push(Line {
                    row: path.to_vec(),
                    after: k,
                    at,
                    fresh: Fresh {
                        axis,
                        before: two[0].last(),
                        after: two[1].first(),
                        span: two[1].clear(axis, two[0].clear(axis, both, End::After), End::Before),
                    },
                });
            }
            for (k, pane) in children.iter().enumerate() {
                if let Pane::Cross(c) = pane {
                    let span = Span {
                        from: from(k),
                        to: to(k),
                    };
                    let path: Vec<usize> = path.iter().copied().chain([k]).collect();
                    row(c, axis.other(), area.with(axis, span), &path, out);
                }
            }
        }
        let mut out = Vec::new();
        if let Tree::Row(axis, panes) = self {
            row(panes, *axis, Area::WHOLE, &[], &mut out);
        }
        out
    }

    /// The tree with panes `k` and the one after it, of the row at `path`, in each other's places:
    /// the line between them stays, and the lines inside each go with it, scaled to its new span.
    /// The focus goes with its pane.
    pub(crate) fn swap(self, path: &[usize], k: usize) -> Tree<L> {
        fn at<L>(pane: Pane<L>, axis: Axis, area: Area, path: &[usize], k: usize) -> Pane<L> {
            let Pane::Cross(row) = pane else { return pane };
            let flat = row.flat();
            let whole = area.along(axis);
            if let Some((&child, rest)) = path.split_first() {
                let inner = area.with(axis, flat.span(child, whole));
                flat.on(child, |c| at(c, axis.other(), inner, rest, k))
            } else {
                let (a, b) = (flat.span(k, whole), flat.span(k + 1, whole));
                let carried = |pane: Pane<L>, from: Span, to: Span| {
                    pane.relined(axis.other(), axis, &|p| from.carried(p, to))
                };
                flat.swap(k, |x, y| (carried(y, b, a), carried(x, a, b)))
            }
            .pane()
        }
        self.on_pane(|axis, pane| at(pane, axis, Area::WHOLE, path, k))
    }

    /// `new` beside the pane at `spot`: in that pane's row where it runs along the spot's axis, and
    /// else in a new row that the two of them are. One line is added, inside the pane at the spot,
    /// where `line` puts it. The focus stays. Answers the path of `new` too.
    pub(crate) fn insert(
        self,
        spot: &Spot<'_>,
        new: L,
        line: &impl Fn(Fresh<'_, L>) -> Place,
    ) -> (Tree<L>, Vec<usize>) {
        let mut path = spot.path.to_vec();
        let k = match path.last() {
            Some(_) if self.runs(spot.path) == spot.axis => path.pop().unwrap_or(0),
            _ => 0,
        };
        path.push(beside(k, spot.side));
        let (axis, pane) = self.pane();
        // The whole tree has no row around it: the new row is the outermost, and runs as asked.
        let axis = if spot.path.is_empty() {
            spot.axis
        } else {
            axis
        };
        let pane = inserted(pane, axis, Area::WHOLE, spot.path, spot, new, line);
        (Tree::of(axis, pane), path)
    }

    /// The tree without the pane at `path`, and that pane; a row left with one pane is that pane,
    /// and a row that this leaves inside one of its own axis joins it. No line that stays moves.
    /// The whole tree, and no pane, where `path` is empty or names none.
    pub(crate) fn remove(self, path: &[usize]) -> (Tree<L>, Option<Pane<L>>) {
        let (axis, pane) = self.pane();
        match removed(pane, path) {
            (Left::Pane(pane), gone) => (Tree::of(axis, pane), gone),
            (Left::Joins(row), gone) => (Tree::Row(axis.other(), row), gone),
        }
    }

    /// The tree with the line after pane `k` of the row at `path` at `to`. A line that this would
    /// leave on the wrong side of it, in this row, in a row around it or inside a pane of either,
    /// takes the same place.
    pub(crate) fn slide(self, path: &[usize], k: usize, to: Place) -> Tree<L> {
        let line = self.runs(&[path, &[k]].concat());
        self.on_pane(|axis, pane| slid(pane, axis, line, path, k, to))
    }

    /// Whether every row's lines are in order and inside the span the row has.
    pub(crate) fn ordered(&self) -> bool {
        fn row<L>(panes: &Panes<L>, axis: Axis, area: Area) -> bool {
            let whole = area.along(axis);
            let mut from = whole.from;
            let mut lines = panes.lines();
            panes.panes().all(|pane| {
                let to = lines.next().unwrap_or(whole.to);
                let span = Span { from, to };
                from = to;
                let inner = area.with(axis, span);
                span.from <= to
                    && to <= whole.to
                    && match pane {
                        Pane::Leaf(_) => true,
                        Pane::Cross(c) => row(c, axis.other(), inner),
                    }
            })
        }
        match self {
            Tree::Leaf(_) => true,
            Tree::Row(axis, panes) => row(panes, *axis, Area::WHOLE),
        }
    }

    /// The same tree with the lines of each row where `places` puts them, which reads the row and
    /// the span it has once the lines of the rows around it stand; one place for each line.
    pub(crate) fn placed(self, places: &impl Fn(&Bare<'_, L>) -> Vec<Place>) -> Tree<L> {
        fn row<L>(
            pane: Pane<L>,
            axis: Axis,
            area: Area,
            path: &[usize],
            places: &impl Fn(&Bare<'_, L>) -> Vec<Place>,
        ) -> Pane<L> {
            let Pane::Cross(panes) = pane else {
                return pane;
            };
            let span = area.along(axis);
            let lines = places(&Bare {
                path,
                axis,
                span,
                panes: panes.panes().collect(),
            });
            let mut flat = panes.flat();
            for ((line, _), at) in flat.rest.iter_mut().zip(lines) {
                *line = span.clamp(at);
            }
            (0..flat.len())
                .fold(flat, |flat, k| {
                    let area = area.with(axis, flat.span(k, span));
                    let path: Vec<usize> = path.iter().copied().chain([k]).collect();
                    flat.on(k, |pane| row(pane, axis.other(), area, &path, places))
                })
                .pane()
        }
        self.on_pane(|axis, pane| row(pane, axis, Area::WHOLE, &[], places))
    }

    /// The same tree with every line at the start: two trees that differ in their lines alone are
    /// equal without them.
    pub(crate) fn unlined(self) -> Tree<L> {
        self.placed(&|row| vec![Place::START; row.panes.len() - 1])
    }

    /// How the rows stand in each other: the outermost axis, and the row and place of each line.
    /// Two trees of one shape differ in their leaves, their lines' places and their focus.
    pub(crate) fn shape(&self) -> (Axis, Vec<(Vec<usize>, usize)>) {
        let lines = self.lines().into_iter().map(|l| (l.row, l.after));
        (self.runs(&[0]), lines.collect())
    }
}

/// A row whose lines are to be put: its path, the axis it runs along, the span it has, its panes.
pub(crate) struct Bare<'t, L> {
    pub path: &'t [usize],
    pub axis: Axis,
    pub span: Span,
    pub panes: Vec<&'t Pane<L>>,
}

/// The row `pane` is, changed by `row`, with its pane `k` made by `child`; a leaf as it is.
fn on_child<L>(
    pane: Pane<L>,
    k: usize,
    row: impl FnOnce(&mut Flat<L>),
    child: impl FnOnce(Pane<L>) -> Pane<L>,
) -> Pane<L> {
    let Pane::Cross(panes) = pane else {
        return pane;
    };
    let mut flat = panes.flat();
    row(&mut flat);
    flat.on(k, child).pane()
}

fn inserted<L>(
    pane: Pane<L>,
    axis: Axis,
    area: Area,
    path: &[usize],
    spot: &Spot<'_>,
    new: L,
    line: &impl Fn(Fresh<'_, L>) -> Place,
) -> Pane<L> {
    let place = |there: &Pane<L>, span: Span| {
        let span = there.clear(spot.axis, span, spot.side);
        let (before, after) = match spot.side {
            End::After => (there.last(), &new),
            End::Before => (&new, there.first()),
        };
        span.clamp(line(Fresh {
            axis: spot.axis,
            before,
            after,
            span,
        }))
    };
    match (path, pane) {
        ([], pane) => {
            let at = place(&pane, area.along(spot.axis));
            let mut flat = Flat {
                first: pane,
                rest: Vec::new(),
                at: 0,
            };
            flat.insert(beside(0, spot.side), Pane::Leaf(new), at, spot.side);
            flat.pane()
        }
        (&[k], Pane::Cross(row)) if axis == spot.axis && k < row.len() => {
            let mut flat = row.flat();
            let span = flat.span(k, area.along(axis));
            if let Some(at) = flat.get(k).map(|there| place(there, span)) {
                flat.insert(beside(k, spot.side), Pane::Leaf(new), at, spot.side);
            }
            flat.pane()
        }
        ([k, rest @ ..], Pane::Cross(row)) => {
            let flat = row.flat();
            let inner = area.with(axis, flat.span(*k, area.along(axis)));
            flat.on(*k, |child| {
                inserted(child, axis.other(), inner, rest, spot, new, line)
            })
            .pane()
        }
        (_, pane @ Pane::Leaf(_)) => pane,
    }
}

/// Where a pane put on `side` of pane `k` stands.
fn beside(k: usize, side: End) -> usize {
    match side {
        End::Before => k,
        End::After => k + 1,
    }
}

fn removed<L>(pane: Pane<L>, path: &[usize]) -> (Left<L>, Option<Pane<L>>) {
    let (row, k, rest) = match (pane, path.split_first()) {
        (Pane::Cross(row), Some((&k, rest))) => (row, k, rest),
        (pane, _) => return (Left::Pane(pane), None),
    };
    let mut flat = row.flat();
    if rest.is_empty() {
        let gone = flat.remove(k);
        return (flat.left(), gone);
    }
    let mut gone = None;
    let flat = flat.reduce(k, |child| {
        let (left, pane) = removed(child, rest);
        gone = pane;
        left
    });
    (Left::Pane(flat.pane()), gone)
}

/// The row at `path` in `pane`, whose lines run along `line`, with its line `k` at `to`, and every
/// line that would be on the wrong side of it at the same place (`Tree::slide`).
fn slid<L>(pane: Pane<L>, own: Axis, line: Axis, path: &[usize], k: usize, to: Place) -> Pane<L> {
    let Pane::Cross(row) = pane else { return pane };
    let mut flat = row.flat();
    // The panes before the line, and in the row of the line or one around it, the pane with it.
    let (child, rest) = match path.split_first() {
        Some((&child, rest)) => (Some(child), rest),
        None => (None, path),
    };
    let before = |p: Place| p.min(to);
    let after = |p: Place| p.max(to);
    if own == line {
        for (i, (at, _)) in flat.rest.iter_mut().enumerate() {
            *at = match child {
                None if i == k => to,
                Some(child) if i >= child => after(*at),
                None if i > k => after(*at),
                None | Some(_) => before(*at),
            };
        }
    }
    (0..flat.len())
        .fold(flat, |flat, i| {
            flat.on(i, |pane| match child {
                Some(child) if i == child => slid(pane, own.other(), line, rest, k, to),
                _ if own != line => pane,
                _ if i <= child.unwrap_or(k) => pane.relined(own.other(), line, &before),
                _ => pane.relined(own.other(), line, &after),
            })
        })
        .pane()
}
