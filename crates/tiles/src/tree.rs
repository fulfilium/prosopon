//! The panes of a desk: one, or a row of them. A pane is named by the steps to it: its place in the
//! outermost row, then in the row it holds, and so on; no step is the whole tree.

use serde::{Deserialize, Serialize};

use super::panes::{Axis, End, Flat, Pane, Panes};
use super::path::{Path, RUNS};
use super::place::{Place, Span};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tree<L> {
    Path(Path<L>),
    /// The outermost row and the axis it runs along; each row in it runs across the one it is in.
    Row(Axis, Panes<Pane<L>>),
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

/// What a line stands between two of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Between {
    Panes,
    Pages,
}

/// A line that is new: the axis its row runs along, the last page before it, the first after it,
/// and the span of the pane it divides that no line of the same axis inside the pane crosses, so
/// that a line that opens moves none.
pub(crate) struct Fresh<'t, L> {
    pub axis: Axis,
    pub before: &'t L,
    pub after: &'t L,
    pub span: Span,
}

/// Where a pane goes: beside the one at `steps`, on `side` of it along `axis`.
pub(crate) struct Spot<'p> {
    pub steps: &'p [usize],
    pub axis: Axis,
    pub side: End,
}

impl<L> Tree<L> {
    /// The pane this tree is, and the axis its row runs along if it is one.
    fn pane(self) -> (Axis, Pane<L>) {
        match self {
            Tree::Path(p) => (Axis::Across, Pane::Path(p)),
            Tree::Row(axis, row) => (axis, Pane::Cross(Box::new(row))),
        }
    }

    pub(crate) fn of(axis: Axis, pane: Pane<L>) -> Tree<L> {
        match pane {
            Pane::Path(p) => Tree::Path(p),
            Pane::Cross(row) => Tree::Row(axis, *row),
        }
    }

    /// The tree with its pane made by `f`, which keeps the axis.
    pub(crate) fn on_pane(self, f: impl FnOnce(Axis, Pane<L>) -> Pane<L>) -> Tree<L> {
        let (axis, pane) = self.pane();
        Tree::of(axis, f(axis, pane))
    }

    pub fn map<'a, M>(&'a self, f: &impl Fn(&'a L) -> M) -> Tree<M> {
        self.each(&|path| path.map(f))
    }

    /// With each path made by `f` from itself.
    pub(crate) fn each<'a, M>(&'a self, f: &impl Fn(&'a Path<L>) -> Path<M>) -> Tree<M> {
        match self {
            Tree::Path(p) => Tree::Path(f(p)),
            Tree::Row(axis, row) => Tree::Row(*axis, row.map(&|p: &'a Pane<L>| p.each(f))),
        }
    }

    /// The path of each pane, in order.
    pub fn paths(&self) -> Vec<&Path<L>> {
        self.runs()
            .into_iter()
            .filter_map(|run| match run.parts {
                Parts::Panes(_) => None,
                Parts::Pages(path) => Some(path),
            })
            .collect()
    }

    /// The path in focus.
    pub fn path(&self) -> &Path<L> {
        match self {
            Tree::Path(p) => p,
            Tree::Row(_, row) => row.focus.path(),
        }
    }

    /// The pages in order.
    pub fn leaves(&self) -> Vec<&L> {
        match self {
            Tree::Path(p) => p.pages(),
            Tree::Row(_, row) => row.panes().flat_map(Pane::leaves).collect(),
        }
    }

    /// The page in focus.
    pub fn focused(&self) -> &L {
        self.path().focused()
    }

    /// The steps to the pane with the first page that `is` holds of, and the page's place in it.
    pub(crate) fn find(&self, is: &impl Fn(&L) -> bool) -> Option<(Vec<usize>, usize)> {
        self.runs().into_iter().find_map(|run| match run.parts {
            Parts::Panes(_) => None,
            Parts::Pages(path) => {
                let k = path.pages().into_iter().position(is)?;
                Some((run.steps, k))
            }
        })
    }

    /// The steps to the pane in focus.
    pub(crate) fn here(&self) -> Vec<usize> {
        let mut steps = Vec::new();
        let mut at = match self {
            Tree::Path(_) => return steps,
            Tree::Row(_, row) => row,
        };
        loop {
            steps.push(at.index());
            match &at.focus {
                Pane::Path(_) => return steps,
                Pane::Cross(row) => at = row,
            }
        }
    }

    /// The axis of the row the pane at `steps` is in; across for the whole tree, which is in none.
    pub(crate) fn axis(&self, steps: &[usize]) -> Axis {
        match self {
            Tree::Row(axis, _) if steps.len() % 2 == 1 => *axis,
            Tree::Row(axis, _) if !steps.is_empty() => axis.other(),
            Tree::Path(_) | Tree::Row(_, _) => Axis::Across,
        }
    }

    /// The tree focused on the pane at `steps`, and in that pane where it was; a steps that names no
    /// pane leaves the focus where it stops naming one.
    pub(crate) fn focus(self, steps: &[usize]) -> Tree<L> {
        fn along<L>(pane: Pane<L>, steps: &[usize]) -> Pane<L> {
            let (Pane::Cross(row), Some((&k, rest))) = (&pane, steps.split_first()) else {
                return pane;
            };
            if k >= row.len() {
                return pane;
            }
            on_child(pane, k, |flat| flat.at = k, |child| along(child, rest))
        }
        self.on_pane(|_, pane| along(pane, steps))
    }

    /// The tree with the path of the pane at `steps` made by `f` from itself and the part of the
    /// whole that the pane has across.
    pub(crate) fn on_path(
        self,
        steps: &[usize],
        f: impl FnOnce(Span, Path<L>) -> Path<L>,
    ) -> Tree<L> {
        fn at<L>(
            pane: Pane<L>,
            axis: Axis,
            area: Area,
            steps: &[usize],
            f: impl FnOnce(Span, Path<L>) -> Path<L>,
        ) -> Pane<L> {
            match (steps.split_first(), pane) {
                (None, Pane::Path(path)) => Pane::Path(f(area.along(RUNS), path)),
                (Some((&k, rest)), Pane::Cross(row)) => {
                    let flat = row.flat();
                    let inner = area.with(axis, flat.span(k, area.along(axis)));
                    flat.on(k, |child| at(child, axis.other(), inner, rest, f))
                        .pane()
                }
                (None, pane @ Pane::Cross(_)) | (Some(_), pane @ Pane::Path(_)) => pane,
            }
        }
        self.on_pane(|axis, pane| at(pane, axis, Area::WHOLE, steps, f))
    }

    /// The panes of the row that holds the pane at `steps`; none for the whole tree.
    pub(crate) fn siblings(&self, steps: &[usize]) -> Vec<&Pane<L>> {
        let (Tree::Row(_, row), Some((_, above))) = (self, steps.split_last()) else {
            return Vec::new();
        };
        let mut row = row;
        for &k in above {
            match row.panes().nth(k) {
                Some(Pane::Cross(c)) => row = c,
                Some(Pane::Path(_)) | None => return Vec::new(),
            }
        }
        row.panes().collect()
    }

    /// Every row and every path, each before those in it.
    pub(crate) fn runs(&self) -> Vec<Run<'_, L>> {
        fn within<'t, L>(
            pane: &'t Pane<L>,
            own: Axis,
            area: Area,
            steps: Vec<usize>,
            out: &mut Vec<Run<'t, L>>,
        ) {
            let run = Run::of(pane, own, area, steps);
            let (steps, places) = (run.steps.clone(), run.spans());
            out.push(run);
            if let Pane::Cross(row) = pane {
                for (k, (pane, span)) in row.panes().zip(places).enumerate() {
                    let steps = steps.iter().copied().chain([k]).collect();
                    within(pane, own.other(), area.with(own, span), steps, out);
                }
            }
        }
        let mut out = Vec::new();
        match self {
            Tree::Path(path) => out.push(Run::path(path, Span::WHOLE, Vec::new())),
            Tree::Row(axis, row) => {
                let run = Run::row(row, *axis, Span::WHOLE, Vec::new());
                let spans = run.spans();
                out.push(run);
                for (k, (pane, span)) in row.panes().zip(spans).enumerate() {
                    let area = Area::WHOLE.with(*axis, span);
                    within(pane, axis.other(), area, vec![k], &mut out);
                }
            }
        }
        out
    }

    /// The tree with panes `k` and the one after it, of the row at `steps`, in each other's places:
    /// the line between them stays, and the lines inside each go with it, scaled to its new span.
    /// The focus goes with its pane.
    pub(crate) fn swap(self, steps: &[usize], k: usize) -> Tree<L> {
        fn at<L>(pane: Pane<L>, axis: Axis, area: Area, steps: &[usize], k: usize) -> Pane<L> {
            let Pane::Cross(row) = pane else { return pane };
            let flat = row.flat();
            let whole = area.along(axis);
            if let Some((&child, rest)) = steps.split_first() {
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
        self.on_pane(|axis, pane| at(pane, axis, Area::WHOLE, steps, k))
    }

    /// `new` beside the pane at `spot`: in that pane's row where it runs along the spot's axis, and
    /// else in a new row that the two of them are. One line is added, inside the pane at the spot,
    /// where `line` puts it. The focus stays. Answers the steps of `new` too.
    pub(crate) fn insert(
        self,
        spot: &Spot<'_>,
        new: Path<L>,
        line: &impl Fn(Fresh<'_, L>) -> Place,
    ) -> (Tree<L>, Vec<usize>) {
        let (row, k) = match spot.steps.split_last() {
            Some((&k, row)) if self.axis(spot.steps) == spot.axis => (row, k),
            Some(_) | None => (spot.steps, 0),
        };
        let steps = row.iter().copied().chain([beside(k, spot.side)]).collect();
        let (axis, pane) = self.pane();
        // The whole tree has no row around it: the new row is the outermost, and runs as asked.
        let axis = if spot.steps.is_empty() {
            spot.axis
        } else {
            axis
        };
        let pane = inserted(pane, axis, Area::WHOLE, spot.steps, spot, new, line);
        (Tree::of(axis, pane), steps)
    }

    /// The tree without the pane at `steps`, and that pane; a row left with one pane is that pane,
    /// and a row that this leaves inside one of its own axis joins it. No line that stays moves.
    /// The whole tree, and no pane, where `steps` is empty or names none.
    pub(crate) fn remove(self, steps: &[usize]) -> (Tree<L>, Option<Pane<L>>) {
        let (axis, pane) = self.pane();
        match removed(pane, steps) {
            (Path::One(pane), gone) => (Tree::of(axis, pane), gone),
            (Path::Row(row), gone) => (Tree::Row(axis.other(), row), gone),
        }
    }

    /// The tree with the line after pane `k` of the row at `steps` at `to`. A line that this would
    /// leave on the wrong side of it, in this row, in a row around it or inside a pane of either,
    /// takes the same place.
    pub(crate) fn slide(self, (between, steps, k): &At, to: Place) -> Tree<L> {
        let line = match between {
            Between::Panes => self.axis(&[steps, &[*k][..]].concat()),
            Between::Pages => RUNS,
        };
        self.on_pane(|axis, pane| slid(pane, axis, line, steps, *k, to))
    }

    /// The line between the page `before` and the page `after` of the row they are apart in: the
    /// one between their panes, or between the two in one path.
    pub(crate) fn between(
        &self,
        before: &impl Fn(&L) -> bool,
        after: &impl Fn(&L) -> bool,
    ) -> Option<At> {
        let ((mut row, k), (other, next)) = (self.find(before)?, self.find(after)?);
        if row == other {
            return (next == k + 1).then_some((Between::Pages, row, k));
        }
        let shared = row.iter().zip(&other).take_while(|(a, b)| a == b).count();
        let (&k, &next) = (row.get(shared)?, other.get(shared)?);
        row.truncate(shared);
        (next == k + 1).then_some((Between::Panes, row, k))
    }

    /// Whether the lines of every row and path are in order and inside the span it has.
    pub(crate) fn ordered(&self) -> bool {
        self.runs().iter().all(|run| {
            let from = std::iter::once(run.span.from);
            let to = std::iter::once(run.span.to);
            from.chain(run.lines.iter().copied()).chain(to).is_sorted()
        })
    }

    /// The same tree with the lines of each row and each path where `places` puts them, which reads
    /// it and the span it has once the lines of the rows around it stand; one place for each line.
    pub(crate) fn placed(self, places: &impl Fn(&Run<'_, L>) -> Vec<Place>) -> Tree<L> {
        fn within<L>(
            pane: Pane<L>,
            own: Axis,
            area: Area,
            steps: Vec<usize>,
            places: &impl Fn(&Run<'_, L>) -> Vec<Place>,
        ) -> Pane<L> {
            let run = Run::of(&pane, own, area, steps);
            let (lines, span) = (places(&run), run.span);
            let steps = run.steps;
            match pane {
                Pane::Path(path) => Pane::Path(path.flat().lined(span, lines).path()),
                Pane::Cross(row) => {
                    let flat = row.flat().lined(span, lines);
                    (0..flat.len())
                        .fold(flat, |flat, k| {
                            let area = area.with(own, flat.span(k, span));
                            let steps = steps.iter().copied().chain([k]).collect();
                            flat.on(k, |pane| within(pane, own.other(), area, steps, places))
                        })
                        .pane()
                }
            }
        }
        self.on_pane(|axis, pane| within(pane, axis, Area::WHOLE, Vec::new(), places))
    }

    /// The same tree with every line at the start: two trees that differ in their lines alone are
    /// equal without them.
    pub(crate) fn unlined(self) -> Tree<L> {
        self.placed(&|row| vec![Place::START; row.lines.len()])
    }

    /// How the rows and the paths stand in each other: the outermost axis, and each line's name.
    /// Two trees of one shape differ in their pages, their lines' places and their focus.
    pub(crate) fn shape(&self) -> (Axis, Vec<At>) {
        let runs = self.runs();
        let lines = runs
            .iter()
            .flat_map(|run| (0..run.lines.len()).map(|k| run.name(k)));
        (self.axis(&[0]), lines.collect())
    }
}

/// The name of a line: what it stands between, the steps to their row or path, and its place there.
pub(crate) type At = (Between, Vec<usize>, usize);

/// A row or a path as it stands: the steps to it, the axis it runs along, the span it has, its
/// lines and what is in it.
pub(crate) struct Run<'t, L> {
    pub steps: Vec<usize>,
    pub axis: Axis,
    pub span: Span,
    pub lines: Vec<Place>,
    pub parts: Parts<'t, L>,
}

pub(crate) enum Parts<'t, L> {
    Panes(Vec<&'t Pane<L>>),
    Pages(&'t Path<L>),
}

impl<'t, L> Run<'t, L> {
    /// `pane`, which is a row along `own` if it is one.
    fn of(pane: &'t Pane<L>, own: Axis, area: Area, steps: Vec<usize>) -> Run<'t, L> {
        match pane {
            Pane::Path(path) => Run::path(path, area.along(RUNS), steps),
            Pane::Cross(row) => Run::row(row, own, area.along(own), steps),
        }
    }

    fn path(path: &'t Path<L>, span: Span, steps: Vec<usize>) -> Run<'t, L> {
        Run {
            steps,
            axis: RUNS,
            span,
            lines: path.lines().collect(),
            parts: Parts::Pages(path),
        }
    }

    fn row(row: &'t Panes<Pane<L>>, axis: Axis, span: Span, steps: Vec<usize>) -> Run<'t, L> {
        Run {
            steps,
            axis,
            span,
            lines: row.lines().collect(),
            parts: Parts::Panes(row.panes().collect()),
        }
    }

    /// What each pane or page has of the span.
    fn spans(&self) -> Vec<Span> {
        let from = std::iter::once(self.span.from).chain(self.lines.iter().copied());
        let to = self.lines.iter().copied().chain([self.span.to]);
        from.zip(to).map(|(from, to)| Span { from, to }).collect()
    }

    pub fn name(&self, k: usize) -> At {
        let between = match self.parts {
            Parts::Panes(_) => Between::Panes,
            Parts::Pages(_) => Between::Pages,
        };
        (between, self.steps.clone(), k)
    }

    /// The two pages each line stands between.
    pub fn sides(&self) -> Vec<(&'t L, &'t L)> {
        match &self.parts {
            Parts::Panes(panes) => {
                let two = panes.windows(2);
                two.map(|two| (two[0].last(), two[1].first())).collect()
            }
            Parts::Pages(path) => {
                let pages = path.pages();
                pages.windows(2).map(|two| (two[0], two[1])).collect()
            }
        }
    }
}

/// The row `pane` is, changed by `row`, with its pane `k` made by `child`; a path as it is.
fn on_child<L>(
    pane: Pane<L>,
    k: usize,
    row: impl FnOnce(&mut Flat<Pane<L>>),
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
    steps: &[usize],
    spot: &Spot<'_>,
    new: Path<L>,
    line: &impl Fn(Fresh<'_, L>) -> Place,
) -> Pane<L> {
    let place = |there: &Pane<L>, span: Span| {
        let span = there.clear(spot.axis, span, spot.side);
        let (before, after) = match spot.side {
            End::After => (there.last(), new.first()),
            End::Before => (new.last(), there.first()),
        };
        span.clamp(line(Fresh {
            axis: spot.axis,
            before,
            after,
            span,
        }))
    };
    match (steps, pane) {
        ([], pane) => {
            let at = place(&pane, area.along(spot.axis));
            let mut flat = Flat {
                first: pane,
                rest: Vec::new(),
                at: 0,
            };
            flat.insert(beside(0, spot.side), Pane::Path(new), at, spot.side);
            flat.pane()
        }
        (&[k], Pane::Cross(row)) if axis == spot.axis && k < row.len() => {
            let mut flat = row.flat();
            let span = flat.span(k, area.along(axis));
            if let Some(at) = flat.get(k).map(|there| place(there, span)) {
                flat.insert(beside(k, spot.side), Pane::Path(new), at, spot.side);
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
        (_, pane @ Pane::Path(_)) => pane,
    }
}

/// Where a pane put on `side` of pane `k` stands.
fn beside(k: usize, side: End) -> usize {
    match side {
        End::Before => k,
        End::After => k + 1,
    }
}

fn removed<L>(pane: Pane<L>, steps: &[usize]) -> (Path<Pane<L>>, Option<Pane<L>>) {
    let (row, k, rest) = match (pane, steps.split_first()) {
        (Pane::Cross(row), Some((&k, rest))) => (row, k, rest),
        (pane, _) => return (Path::One(pane), None),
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
    (Path::One(flat.pane()), gone)
}

/// The row at `steps` in `pane`, whose lines run along `line`, with its line `k` at `to`, and every
/// line that would be on the wrong side of it at the same place (`Tree::slide`).
fn slid<L>(pane: Pane<L>, own: Axis, line: Axis, steps: &[usize], k: usize, to: Place) -> Pane<L> {
    fn moved<T>(flat: &mut Flat<T>, child: Option<usize>, k: usize, to: Place) {
        for (i, (at, _)) in flat.rest.iter_mut().enumerate() {
            *at = match child {
                None if i == k => to,
                Some(child) if i >= child => to.max(*at),
                None if i > k => to.max(*at),
                None | Some(_) => to.min(*at),
            };
        }
    }
    // The panes before the line, and in the row of the line or one around it, the pane with it.
    let (child, rest) = match steps.split_first() {
        Some((&child, rest)) => (Some(child), rest),
        None => (None, steps),
    };
    let mut flat = match pane {
        Pane::Path(path) => {
            let mut flat = path.flat();
            moved(&mut flat, child, k, to);
            return Pane::Path(flat.path());
        }
        Pane::Cross(row) => row.flat(),
    };
    let before = |p: Place| p.min(to);
    let after = |p: Place| p.max(to);
    if own == line {
        moved(&mut flat, child, k, to);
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
