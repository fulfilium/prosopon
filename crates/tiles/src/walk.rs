//! Which leaves are drawn, and where. Each row takes the first of its arrangements whose panes are
//! all drawn whole in its rectangle, and the last one when none does. A path is a row of pages, and
//! a pane is drawn whole where it has room for the page in focus, so the panes come first and then
//! the pages in each. Which run a row takes does not depend on where its own lines stand.

use super::Tile;
use super::measures::Measures;
use super::needs::{self, Crumbs, Needs};
use super::panes::{Axis, Pane, Panes};
use super::path::{Path, RUNS};
use super::place::{Place, Scale, Span, stand};
use super::px::{Px, Rect, Size, Viewport};
use super::tree::{Area, Tree};

pub(crate) struct Drawn<'t, L> {
    pub rect: Rect,
    pub of: Of<'t, L>,
}

pub(crate) enum Of<'t, L> {
    Leaf(&'t L),
    Split(Box<Split<'t, L>>),
}

/// What a row holds: a pane, or a page where the row is a path.
pub(crate) enum Slot<'t, L> {
    Pane(&'t Pane<L>),
    Page(&'t L),
}

// Derived, these would ask `L: Copy` for a value of references.
impl<L> Clone for Slot<'_, L> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<L> Copy for Slot<'_, L> {}

impl<'t, L> Slot<'t, L> {
    pub(crate) fn focused(self) -> &'t L {
        match self {
            Slot::Pane(pane) => pane.focused(),
            Slot::Page(page) => page,
        }
    }

    pub(crate) fn first(self) -> &'t L {
        match self {
            Slot::Pane(pane) => pane.first(),
            Slot::Page(page) => page,
        }
    }

    pub(crate) fn last(self) -> &'t L {
        match self {
            Slot::Pane(pane) => pane.last(),
            Slot::Page(page) => page,
        }
    }
}

/// A row of panes or of pages, which are drawn by one rule.
struct Line<'t, L> {
    own: Axis,
    slots: Vec<Slot<'t, L>>,
    lines: Vec<Place>,
    focus: usize,
}

impl<'t, L> Line<'t, L> {
    fn of<T>(row: &'t Panes<T>, own: Axis, slot: impl Fn(&'t T) -> Slot<'t, L>) -> Line<'t, L> {
        Line {
            own,
            slots: row.panes().map(slot).collect(),
            lines: row.lines().collect(),
            focus: row.index(),
        }
    }
}

/// A row as it is drawn: a run of its slots from `first` on.
pub(crate) struct Split<'t, L> {
    pub slots: Vec<Slot<'t, L>>,
    pub first: usize,
    pub frame: Frame,
    /// The crumb row, where the run leaves a slot out and no row around it has given it one.
    pub band: Option<Rect>,
    /// What the run and the gaps between it cover.
    pub body: Rect,
    pub kids: Vec<Kid<'t, L>>,
    /// Between each two of `kids`.
    pub lines: Vec<Stood>,
}

/// How a row's places are drawn: the lines of two rows are on one scale where the two have one
/// frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Frame {
    pub own: Axis,
    /// The axis the row is drawn on: the other one in a turned row.
    pub axis: Axis,
    pub scale: Scale,
}

pub(crate) struct Kid<'t, L> {
    pub slot: Slot<'t, L>,
    /// The least length it is drawn whole at along each axis, as long as it is along the other.
    pub least: Size,
    pub drawn: Drawn<'t, L>,
}

/// A line as it is drawn: the middle of the gap at `at`, which is `scale.px(place)` unless a pane
/// would be under its least length there.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Stood {
    pub place: Place,
    /// The place it is drawn at: its own, or the one nearest `at`.
    pub shown: Place,
    pub at: Px,
}

impl Stood {
    fn new(place: Place, at: Px, scale: Scale) -> Stood {
        let shown = if scale.px(place) == at {
            place
        } else {
            scale.place(at)
        };
        Stood { place, shown, at }
    }
}

#[derive(Debug, Clone, Copy)]
struct Arrangement {
    axis: Axis,
    first: usize,
    len: usize,
}

/// A row's arrangements but the last, which is the focused pane alone: every run that holds
/// the focused pane, the longer first; of one length, the row's own axis before the other, and
/// on each the runs that reach further after the focus first.
fn arrangements(axis: Axis, len: usize, focus: usize) -> impl Iterator<Item = Arrangement> {
    (2..=len).rev().flat_map(move |k| {
        [axis, axis.other()].into_iter().flat_map(move |axis| {
            (focus.saturating_sub(k - 1)..=focus.min(len - k))
                .rev()
                .map(move |first| Arrangement {
                    axis,
                    first,
                    len: k,
                })
        })
    })
}

/// The scale of each axis, for the rows that are not turned.
#[derive(Clone, Copy)]
struct Scales {
    across: Scale,
    down: Scale,
}

impl Scales {
    fn over(area: Area, rect: Rect) -> Scales {
        let scale = |axis| Scale {
            span: area.along(axis),
            start: rect.start(axis),
            length: rect.length(axis),
        };
        Scales {
            across: scale(Axis::Across),
            down: scale(Axis::Down),
        }
    }

    fn along(self, axis: Axis) -> Scale {
        match axis {
            Axis::Across => self.across,
            Axis::Down => self.down,
        }
    }
}

/// `tree` drawn on a viewport.
pub(crate) fn walk<'t, L: Tile>(tree: &'t Tree<L>, at: Viewport, m: &Measures) -> Drawn<'t, L> {
    let rect = Rect {
        x: Px(0),
        y: Px(0),
        w: at.w,
        h: at.h,
    };
    let on = On {
        area: Area::WHOLE,
        scales: Scales::over(Area::WHOLE, rect),
        rect,
        floor: Px(0),
        crumbs: Crumbs::Own,
    };
    match tree {
        Tree::Path(p) => path(p, on, m),
        Tree::Row(axis, panes) => row(Line::of(panes, *axis, Slot::Pane), on, m),
    }
}

/// Where a pane is drawn: its part of the whole, the scales of the rows around it, its rectangle,
/// the least height of its flowing pages, and whose crumb row names what it leaves out.
#[derive(Clone, Copy)]
struct On {
    area: Area,
    scales: Scales,
    rect: Rect,
    floor: Px,
    crumbs: Crumbs,
}

fn path<'t, L: Tile>(path: &'t Path<L>, on: On, m: &Measures) -> Drawn<'t, L> {
    match path {
        Path::One(page) => Drawn {
            rect: on.rect,
            of: Of::Leaf(page),
        },
        Path::Row(pages) => row(Line::of(pages, RUNS, Slot::Page), on, m),
    }
}

/// The arrangement a row takes, and what each slot of its run needs there.
fn chosen<L: Tile>(line: &Line<'_, L>, on: On, m: &Measures) -> (Arrangement, Vec<Needs>) {
    let count = line.slots.len();
    let of = |slot: &Slot<'_, L>, floor, crumbs| match slot {
        Slot::Pane(pane) => Needs::of(pane, line.own.other(), floor, crumbs, m),
        Slot::Page(page) => Needs::page(*page, floor),
    };
    let each = |floor| -> Vec<Needs> {
        let slots = line.slots.iter();
        slots.map(|s| of(s, floor, Crumbs::Own)).collect()
    };
    let (side, stacked) = (each(on.floor), each(m.tall));
    let run = |a: Arrangement| {
        let needs = if needs::under(a.axis, a.len, on.floor, m) == on.floor {
            &side
        } else {
            &stacked
        };
        &needs[a.first..a.first + a.len]
    };
    let fits = |a: &Arrangement| {
        let joined = Needs::beside(run(*a), a.axis, m);
        let joined = if a.len < count {
            joined.under(on.crumbs, m)
        } else {
            joined
        };
        joined.fits(on.rect)
    };
    if let Some(taken) = arrangements(line.own, count, line.focus).find(fits) {
        return (taken, run(taken).to_vec());
    }
    let alone = Arrangement {
        axis: line.own,
        first: line.focus,
        len: 1,
    };
    let slot = &line.slots[line.focus];
    (alone, vec![of(slot, on.floor, Crumbs::Given)])
}

fn row<'t, L: Tile>(line: Line<'t, L>, on: On, m: &Measures) -> Drawn<'t, L> {
    let (Arrangement { axis, first, len }, needs) = chosen(&line, on, m);
    let On {
        area,
        scales,
        rect,
        floor,
        crumbs,
    } = on;
    let own = line.own;
    let whole = len == line.slots.len();
    let (band, body) = match crumbs {
        Crumbs::Own if !whole => {
            let (band, body) = rect.band(m.row);
            (Some(band), body)
        }
        Crumbs::Own | Crumbs::Given => (None, rect),
    };
    // One slot alone has the crumb row to itself, for what it leaves out in turn.
    let within = if len == 1 { Crumbs::Given } else { Crumbs::Own };
    let span = area.along(own);
    let turned = axis != own;
    let scale = if turned {
        Scale {
            span,
            start: body.start(axis),
            length: body.length(axis),
        }
    } else {
        scales.along(own)
    };
    let (half, other_half) = halves(m);
    let leasts = with_gaps(needs.iter().map(|n| n.least(axis, body)).collect(), m);
    let lines = line.lines.iter().copied();
    let places: Vec<Place> = lines.skip(first).take(len - 1).collect();
    let (start, end) = (body.start(axis), body.start(axis) + body.length(axis));
    let asked: Vec<Px> = places.iter().map(|&p| scale.px(p)).collect();
    let stood = stand(&asked, &leasts, start..end);
    let lines: Vec<Stood> = places
        .into_iter()
        .zip(stood)
        .map(|(place, at)| Stood::new(place, at, scale))
        .collect();
    let kids = line.slots.iter().skip(first).zip(&needs).enumerate();
    let kids = kids.map(|(j, (&slot, need))| {
        let before = j.checked_sub(1);
        let from = before.map_or(start, |i| lines[i].at + other_half);
        let to = lines.get(j).map_or(end, |l| l.at - half);
        let rect = body.cut(axis, from - start, to - from);
        let area = area.with(
            own,
            Span {
                from: before.map_or(span.from, |i| lines[i].shown),
                to: lines.get(j).map_or(span.to, |l| l.shown),
            },
        );
        let scales = if turned {
            Scales::over(area, rect)
        } else {
            scales
        };
        let on = On {
            area,
            scales,
            rect,
            floor: needs::under(axis, len, floor, m),
            crumbs: within,
        };
        Kid {
            slot,
            least: Size {
                w: need.least(Axis::Across, rect),
                h: need.least(Axis::Down, rect),
            },
            drawn: match slot {
                Slot::Page(page) => Drawn {
                    rect,
                    of: Of::Leaf(page),
                },
                Slot::Pane(Pane::Path(p)) => path(p, on, m),
                Slot::Pane(Pane::Cross(c)) => row(Line::of(c, own.other(), Slot::Pane), on, m),
            },
        }
    });
    Drawn {
        rect,
        of: Of::Split(Box::new(Split {
            first,
            frame: Frame { own, axis, scale },
            band,
            body,
            kids: kids.collect(),
            slots: line.slots,
            lines,
        })),
    }
}

/// What each kid of a row is owed along it: its own `leasts`, and its parts of the gaps beside it.
fn with_gaps(mut leasts: Vec<Px>, m: &Measures) -> Vec<Px> {
    let (half, other_half) = halves(m);
    let last = leasts.len() - 1;
    for (j, least) in leasts.iter_mut().enumerate() {
        let before = if j == 0 { Px(0) } else { other_half };
        let after = if j == last { Px(0) } else { half };
        *least = before + *least + after;
    }
    leasts
}

/// The parts of the gap before its line and after it.
pub(crate) fn halves(m: &Measures) -> (Px, Px) {
    let half = Px(m.divider.0 / 2);
    (half, m.divider - half)
}

impl<'t, L> Drawn<'t, L> {
    /// The drawn leaves, in order.
    pub(crate) fn leaves(&self) -> Vec<&'t L> {
        match &self.of {
            Of::Leaf(l) => vec![*l],
            Of::Split(s) => s.kids.iter().flat_map(|k| k.drawn.leaves()).collect(),
        }
    }
}

impl<L> Split<'_, L> {
    /// Where the line after kid `j` may be drawn so that no other line moves and no pane is under
    /// its least length.
    pub(crate) fn range(&self, j: usize, m: &Measures) -> std::ops::Range<Px> {
        let (half, other_half) = halves(m);
        let axis = self.frame.axis;
        let turned = axis != self.frame.own;
        let low = self.kids[j].bound(axis, Way::End, turned) + half;
        let high = self.kids[j + 1].bound(axis, Way::Start, turned) - other_half;
        low..high
    }
}

/// Which end of a pane a line moves.
#[derive(Clone, Copy)]
enum Way {
    Start,
    End,
}

impl<L> Kid<'_, L> {
    /// How near the pane's other end that end of it along `axis` may come, the lines in the pane
    /// left where they are. Those of a turned row are not left: they are drawn over their pane, and
    /// go with it (`scaled`). It is no nearer than the pane's least length, which is more than its
    /// lines ask of a path that draws all its pages: that is owed the crumb row it would then need.
    fn bound(&self, axis: Axis, way: Way, scaled: bool) -> Px {
        let (start, least) = (self.drawn.rect.start(axis), self.least.length(axis));
        let nearest = match way {
            Way::End => start + least,
            Way::Start => start + self.drawn.rect.length(axis) - least,
        };
        let split = match &self.drawn.of {
            Of::Split(s) if !scaled && s.frame.axis == s.frame.own => s,
            Of::Split(_) | Of::Leaf(_) => return nearest,
        };
        let one = |k: &Kid<'_, L>| k.bound(axis, way, false);
        let ends = |kids: &[Kid<'_, L>]| {
            let bounds = kids.iter().map(one);
            match way {
                Way::End => bounds.max(),
                Way::Start => bounds.min(),
            }
        };
        let end_kid = split.kids.len().saturating_sub(1);
        let end = match (split.frame.axis == axis, way) {
            (false, _) => ends(&split.kids),
            (true, Way::End) => ends(&split.kids[end_kid..]),
            (true, Way::Start) => ends(&split.kids[..1]),
        }
        .unwrap_or(nearest);
        // The crumb row stands above the panes it names, and moves with their top.
        let end = match (way, axis, split.band) {
            (Way::Start, Axis::Down, Some(band)) => end - band.h,
            (Way::Start | Way::End, Axis::Across | Axis::Down, _) => end,
        };
        match way {
            Way::End => end.max(nearest),
            Way::Start => end.min(nearest),
        }
    }
}
