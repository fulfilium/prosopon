//! Readings of an arrangement that the laws compare: the rectangle checker, the drawn set, and
//! least sizes computed apart from the module's own.

use std::collections::BTreeSet;

use tiles::{
    Arranged, Axis, Desk, Id, Leaf, Measures, Page, Pane, Panes, Path, Place, Px, Rect, Shape,
    Tree, Viewport,
};

use super::page::Pg;

/// A row, and the axis it runs along. A path is a row of pages, across.
#[derive(Debug, Clone, Copy)]
pub struct Along<'a> {
    pub axis: Axis,
    pub of: Of<'a>,
}

#[derive(Debug, Clone, Copy)]
pub enum Of<'a> {
    Panes(&'a Panes<Pane<Leaf<Pg>>>),
    Pages(&'a Panes<Leaf<Pg>>),
}

/// A page, or a row.
#[derive(Debug, Clone, Copy)]
pub enum Part<'a> {
    Leaf(&'a Leaf<Pg>),
    Row(Along<'a>),
}

impl<'a> Part<'a> {
    fn path(path: &'a Path<Leaf<Pg>>) -> Part<'a> {
        match path {
            Path::One(l) => Part::Leaf(l),
            Path::Row(pages) => Part::Row(Along {
                axis: Axis::Across,
                of: Of::Pages(pages),
            }),
        }
    }

    pub fn of(tree: &'a Tree<Leaf<Pg>>) -> Part<'a> {
        match tree {
            Tree::Path(p) => Part::path(p),
            Tree::Row(axis, panes) => Part::Row(Along {
                axis: *axis,
                of: Of::Panes(panes),
            }),
        }
    }

    pub fn leaves(self) -> Vec<&'a Leaf<Pg>> {
        match self {
            Part::Leaf(l) => vec![l],
            Part::Row(row) => row.parts().into_iter().flat_map(Part::leaves).collect(),
        }
    }
}

impl<'a> Along<'a> {
    pub fn parts(self) -> Vec<Part<'a>> {
        match self.of {
            Of::Pages(pages) => pages.panes().map(Part::Leaf).collect(),
            Of::Panes(panes) => {
                let part = |p: &'a Pane<Leaf<Pg>>| match p {
                    Pane::Path(p) => Part::path(p),
                    Pane::Cross(panes) => Part::Row(Along {
                        axis: other(self.axis),
                        of: Of::Panes(panes),
                    }),
                };
                panes.panes().map(part).collect()
            }
        }
    }

    pub fn index(self) -> usize {
        match self.of {
            Of::Panes(panes) => panes.index(),
            Of::Pages(pages) => pages.index(),
        }
    }

    pub fn lines(self) -> Vec<Place> {
        match self.of {
            Of::Panes(panes) => panes.lines().collect(),
            Of::Pages(pages) => pages.lines().collect(),
        }
    }

    /// The panes that are drawn, by their index.
    pub fn lit(self, drawn: &BTreeSet<Id>) -> Vec<usize> {
        let parts = self.parts();
        (0..parts.len())
            .filter(|&i| holds(parts[i], drawn))
            .collect()
    }
}

/// Every row and every path of two pages or more, with its place: each pane's from the outermost row
/// down.
pub fn rows(t: &Desk<Pg>) -> Vec<(Along<'_>, Vec<usize>)> {
    fn below<'a>(part: Part<'a>, path: &[usize], out: &mut Vec<(Along<'a>, Vec<usize>)>) {
        let Part::Row(row) = part else { return };
        out.push((row, path.to_vec()));
        for (i, p) in row.parts().into_iter().enumerate() {
            below(p, &[path, &[i]].concat(), out);
        }
    }
    let mut out = Vec::new();
    below(Part::of(t.panes()), &[], &mut out);
    out
}

/// A line: the last leaf before it, the first leaf after it, its axis and its place.
pub type Line = (Id, Id, Axis, Place);

/// Every line, in the tree's order.
pub fn lines(t: &Desk<Pg>) -> Vec<Line> {
    let mut out = Vec::new();
    for (row, _) in rows(t) {
        for (two, at) in row.parts().windows(2).zip(row.lines()) {
            let last = *two[0].leaves().last().expect("a pane has a leaf");
            out.push((last.id(), two[1].leaves()[0].id(), row.axis, at));
        }
    }
    out
}

/// The panes but where their lines stand and what the leaves' ids are.
pub fn shape(t: &Desk<Pg>) -> Tree<Pg> {
    unlined(&pages(t))
}

/// The same panes, every line at the start.
pub fn unlined(tree: &Tree<Pg>) -> Tree<Pg> {
    fn flat<T>(was: &Panes<T>, f: impl Fn(&T) -> T) -> Panes<T> {
        let start = Place::at(0).expect("the start");
        let mut panes = was.panes().map(f);
        let first = panes.next().expect("a row has panes");
        let mut rest = panes.map(|p| (start, p));
        let second = rest.next().expect("a row has two panes");
        Panes::new(first, second, rest.collect(), was.index())
    }
    fn path(was: &Path<Pg>) -> Path<Pg> {
        match was {
            Path::One(p) => Path::One(p.clone()),
            Path::Row(pages) => Path::Row(flat(pages, Pg::clone)),
        }
    }
    fn row(was: &Panes<Pane<Pg>>) -> Panes<Pane<Pg>> {
        flat(was, |p| match p {
            Pane::Path(p) => Pane::Path(path(p)),
            Pane::Cross(inner) => Pane::Cross(Box::new(row(inner))),
        })
    }
    match tree {
        Tree::Path(p) => Tree::Path(path(p)),
        Tree::Row(axis, panes) => Tree::Row(*axis, row(panes)),
    }
}

/// The panes with their lines and without their leaves' ids.
pub fn pages(t: &Desk<Pg>) -> Tree<Pg> {
    t.panes().map(&|l| l.page().clone())
}

pub fn pieces(a: &Arranged<Pg>) -> Vec<Rect> {
    a.tiles
        .iter()
        .map(|t| t.rect)
        .chain(a.dividers.iter().map(|d| d.rect))
        .chain(a.rows.iter().map(|r| r.rect))
        .collect()
}

fn area(r: Rect) -> u64 {
    u64::from(r.w.0) * u64::from(r.h.0)
}

pub fn inside(r: Rect, outer: Rect) -> bool {
    r.x >= outer.x
        && r.y >= outer.y
        && r.x.0 + r.w.0 <= outer.x.0 + outer.w.0
        && r.y.0 + r.h.0 <= outer.y.0 + outer.h.0
}

fn overlap(a: Rect, b: Rect) -> bool {
    a.x.0 < b.x.0 + b.w.0 && b.x.0 < a.x.0 + a.w.0 && a.y.0 < b.y.0 + b.h.0 && b.y.0 < a.y.0 + a.h.0
}

/// `rects` lie inside `outer`, overlap pairwise nowhere, and their areas sum to its area: so
/// they cover it exactly.
pub fn covers(rects: &[Rect], outer: Rect) -> Result<(), String> {
    if let Some(r) = rects.iter().find(|r| !inside(**r, outer)) {
        return Err(format!("{r:?} leaves {outer:?}"));
    }
    for (i, a) in rects.iter().enumerate() {
        if let Some(b) = rects[i + 1..].iter().find(|b| overlap(*a, **b)) {
            return Err(format!("{a:?} overlaps {b:?}"));
        }
    }
    let sum: u64 = rects.iter().map(|r| area(*r)).sum();
    if sum == area(outer) {
        Ok(())
    } else {
        Err(format!("areas sum to {sum}, not {}", area(outer)))
    }
}

pub fn screen(at: Viewport) -> Rect {
    Rect {
        x: tiles::Px(0),
        y: tiles::Px(0),
        w: at.w,
        h: at.h,
    }
}

/// The smallest rectangle around the drawn tiles and the dividers between them.
pub fn bounds(a: &Arranged<Pg>) -> Option<Rect> {
    let all: Vec<Rect> = a
        .tiles
        .iter()
        .map(|t| t.rect)
        .chain(a.dividers.iter().map(|d| d.rect))
        .collect();
    bound(&all)
}

fn bound(all: &[Rect]) -> Option<Rect> {
    let left = all.iter().map(|r| r.x.0).min()?;
    let top = all.iter().map(|r| r.y.0).min()?;
    let right = all.iter().map(|r| r.x.0 + r.w.0).max()?;
    let bottom = all.iter().map(|r| r.y.0 + r.h.0).max()?;
    let px = tiles::Px;
    Some(Rect {
        x: px(left),
        y: px(top),
        w: px(right - left),
        h: px(bottom - top),
    })
}

/// The pieces that meet the region lie inside it and cover it.
pub fn region(a: &Arranged<Pg>) -> Result<(), String> {
    let Some(b) = bounds(a) else {
        return Err("nothing drawn".to_owned());
    };
    let within: Vec<Rect> = pieces(a)
        .into_iter()
        .filter(|r| area(*r) > 0 && overlap(*r, b))
        .collect();
    covers(&within, b)
}

pub fn drawn(a: &Arranged<Pg>) -> BTreeSet<Id> {
    a.tiles.iter().map(|t| t.id).collect()
}

pub fn holds(part: Part<'_>, drawn: &BTreeSet<Id>) -> bool {
    part.leaves().iter().any(|l| drawn.contains(&l.id()))
}

/// The tiles of the part's drawn leaves.
fn tiles_of(a: &Arranged<Pg>, part: Part<'_>) -> Option<Rect> {
    let ids: BTreeSet<Id> = part.leaves().iter().map(|l| l.id()).collect();
    let all: Vec<Rect> = a
        .tiles
        .iter()
        .filter(|t| ids.contains(&t.id))
        .map(|t| t.rect)
        .collect();
    bound(&all)
}

/// The axis a row's drawn panes stand along; the row's own where fewer than two are drawn.
pub fn axis_of(a: &Arranged<Pg>, row: Along<'_>) -> Axis {
    let lit: Vec<Rect> = row
        .parts()
        .into_iter()
        .filter_map(|p| tiles_of(a, p))
        .collect();
    match lit.as_slice() {
        [first, second, ..] if first.x.0 + first.w.0 <= second.x.0 => Axis::Across,
        [_, _, ..] => Axis::Down,
        [_] | [] => row.axis,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    Before,
    After,
}

/// What is drawn of `part` reaches its edge on `side` of `axis`: no pane behind stands between
/// it and that edge.
fn full(part: Part<'_>, axis: Axis, side: Side, a: &Arranged<Pg>) -> bool {
    let drawn = drawn(a);
    let row = match part {
        Part::Leaf(l) => return drawn.contains(&l.id()),
        Part::Row(row) => row,
    };
    let parts = row.parts();
    let lit = row.lit(&drawn);
    if matches!(row.of, Of::Pages(_)) {
        return !lit.is_empty();
    }
    if axis_of(a, row) == axis {
        let (edge, end) = match side {
            Side::Before => (lit.first(), 0),
            Side::After => (lit.last(), parts.len() - 1),
        };
        edge.is_some_and(|&i| i == end && full(parts[i], axis, side, a))
    } else {
        !lit.is_empty() && lit.iter().all(|&i| full(parts[i], axis, side, a))
    }
}

/// The row's drawn panes or pages are consecutive, and no pane behind stands between two of them. A
/// path draws its pages after the panes have their room, so it may leave out a page at the line between it and the next pane.
pub fn nothing_between(row: Along<'_>, a: &Arranged<Pg>) -> Result<(), String> {
    let parts = row.parts();
    let lit = row.lit(&drawn(a));
    if lit.windows(2).any(|w| w[1] != w[0] + 1) {
        return Err(format!("drawn panes {lit:?} are not consecutive"));
    }
    let axis = axis_of(a, row);
    for w in lit.windows(2) {
        if !full(parts[w[0]], axis, Side::After, a) || !full(parts[w[1]], axis, Side::Before, a) {
            return Err(format!(
                "a leaf behind stands between panes {} and {}",
                w[0], w[1]
            ));
        }
    }
    Ok(())
}

/// A leaf's least width and height.
pub fn least_of(p: &Pg, floor: Px) -> (u64, u64) {
    match p.shape() {
        Shape::Flows { least } => (u64::from(least.0), u64::from(floor.0)),
        Shape::Paged { least, ratio } => (
            u64::from(least.0),
            (u64::from(least.0) * u64::from(ratio.h.get())).div_ceil(u64::from(ratio.w.get())),
        ),
    }
}

fn combine(all: &[(u64, u64)], axis: Axis, m: &Measures) -> (u64, u64) {
    let gaps = u64::from(m.divider.0) * (all.len().max(1) as u64 - 1);
    let (sum_w, sum_h): (u64, u64) = (all.iter().map(|s| s.0).sum(), all.iter().map(|s| s.1).sum());
    let (max_w, max_h) = (
        all.iter().map(|s| s.0).max().unwrap_or(0),
        all.iter().map(|s| s.1).max().unwrap_or(0),
    );
    match axis {
        Axis::Across => (sum_w + gaps, max_h),
        Axis::Down => (max_w, sum_h + gaps),
    }
}

/// The least height of the flowing pages of `len` panes on `axis`, under `floor`: a stack
/// asks `tall` of them.
pub fn under(axis: Axis, len: usize, floor: Px, m: &Measures) -> Px {
    if axis == Axis::Down && len > 1 {
        m.tall
    } else {
        floor
    }
}

/// The floor the rows around the one at `path` leave the pages there: `tall` once one of them
/// stacks its drawn panes.
pub fn floor_at(a: &Arranged<Pg>, t: &Desk<Pg>, path: &[usize], m: &Measures) -> Px {
    let lit = drawn(a);
    rows(t)
        .into_iter()
        .filter(|(_, around)| path.len() > around.len() && path.starts_with(around))
        .fold(Px(0), |floor, (row, _)| {
            under(axis_of(a, row), row.lit(&lit).len(), floor, m)
        })
}

/// Every size a part can be drawn whole at, one for each choice of axes in it: the meaning the
/// module's smallest sizes stand for, stated by trying them all. A path is whole with its page in
/// focus, and a crumb row for the others.
fn sizes(part: Part<'_>, floor: Px, m: &Measures) -> Vec<(u64, u64)> {
    match part {
        Part::Leaf(l) => vec![least_of(l.page(), floor)],
        Part::Row(Along {
            of: Of::Pages(pages),
            ..
        }) => {
            let (w, h) = least_of(pages.focus.page(), floor);
            vec![(w, h + u64::from(m.row.0))]
        }
        Part::Row(row) => {
            let parts = row.parts();
            let mut all = beside(&parts, row.axis, floor, m);
            all.extend(beside(&parts, other(row.axis), floor, m));
            all
        }
    }
}

pub fn other(axis: Axis) -> Axis {
    match axis {
        Axis::Across => Axis::Down,
        Axis::Down => Axis::Across,
    }
}

/// Every size the parts can be drawn whole at, one after another on `axis`.
pub fn beside(kids: &[Part<'_>], axis: Axis, floor: Px, m: &Measures) -> Vec<(u64, u64)> {
    let floor = under(axis, kids.len(), floor, m);
    let mut all = vec![Vec::new()];
    for kid in kids {
        let kid = sizes(*kid, floor, m);
        all = all
            .iter()
            .flat_map(|so_far: &Vec<(u64, u64)>| {
                kid.iter().map(|s| {
                    let mut next = so_far.clone();
                    next.push(*s);
                    next
                })
            })
            .collect();
    }
    all.iter().map(|one| combine(one, axis, m)).collect()
}

/// The rectangle the part at `path` was given: around its tiles, and the rows and dividers in it.
pub fn given(a: &Arranged<Pg>, part: Part<'_>, path: &[usize]) -> Option<Rect> {
    let ids: BTreeSet<Id> = part.leaves().iter().map(|l| l.id()).collect();
    let all: Vec<Rect> = a
        .tiles
        .iter()
        .filter(|t| ids.contains(&t.id))
        .map(|t| t.rect)
        .chain(
            a.rows
                .iter()
                .filter(|r| r.node.starts_with(path))
                .map(|r| r.rect),
        )
        .chain(
            a.dividers
                .iter()
                .filter(|d| d.node.starts_with(path))
                .map(|d| d.rect),
        )
        .collect();
    bound(&all)
}
