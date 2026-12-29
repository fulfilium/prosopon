//! Which leaves are drawn, and where. Each row takes the first of its arrangements whose panes are
//! all drawn whole in its rectangle, and the last one when none does. Which it takes does not
//! depend on where its lines stand.

use super::Tile;
use super::measures::Measures;
use super::needs::{self, Needs};
use super::panes::{Axis, Pane, Panes};
use super::place::{Place, Scale, Span, stand};
use super::px::{Edge, Px, Rect, Size, Viewport};
use super::tree::{Area, Tree};

/// A viewport's drawing: the workspaces' crumb row, where there are two or more, and the focused
/// one.
pub(crate) struct Whole<'t, L> {
    pub band: Option<Rect>,
    pub workspace: Drawn<'t, L>,
}

pub(crate) struct Drawn<'t, L> {
    pub rect: Rect,
    pub of: Of<'t, L>,
}

pub(crate) enum Of<'t, L> {
    Leaf(&'t L),
    Split(Box<Split<'t, L>>),
}

/// A row as it is drawn: a run of its panes from `first` on.
pub(crate) struct Split<'t, L> {
    pub row: &'t Panes<L>,
    pub first: usize,
    pub frame: Frame,
    /// The crumb row, where the run leaves a pane out.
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
    pub pane: &'t Pane<L>,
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

/// `tree`, the focused one of `workspaces`, drawn on a viewport.
pub(crate) fn walk<'t, L: Tile>(
    tree: &'t Tree<L>,
    workspaces: usize,
    at: Viewport,
    m: &Measures,
) -> Whole<'t, L> {
    let rect = Rect {
        x: Px(0),
        y: Px(0),
        w: at.w,
        h: at.h,
    };
    let (band, rect) = if workspaces > 1 {
        let (band, body) = rect.band(m.row, m.root_row.edge(at));
        (Some(band), body)
    } else {
        (None, rect)
    };
    let workspace = match tree {
        Tree::Leaf(l) => Drawn {
            rect,
            of: Of::Leaf(l),
        },
        Tree::Row(axis, panes) => {
            let scales = Scales::over(Area::WHOLE, rect);
            row(panes, *axis, (Area::WHOLE, scales), rect, Px(0), m)
        }
    };
    Whole { band, workspace }
}

/// The arrangement a row takes in `rect`, and what each pane of its run needs there.
fn chosen<L: Tile>(
    panes: &Panes<L>,
    own: Axis,
    rect: Rect,
    floor: Px,
    m: &Measures,
) -> (Arrangement, Vec<Needs>) {
    let of = |floor| Needs::each(panes, own, floor, m);
    let (side, stacked) = (of(floor), of(m.tall));
    let run = |a: Arrangement| {
        let needs = if needs::under(a.axis, a.len, floor, m) == floor {
            &side
        } else {
            &stacked
        };
        &needs[a.first..a.first + a.len]
    };
    let alone = Arrangement {
        axis: own,
        first: panes.index(),
        len: 1,
    };
    let fits = |a: &Arrangement| {
        let joined = Needs::beside(run(*a), a.axis, m);
        let joined = if a.len < panes.len() {
            joined.under_row(m)
        } else {
            joined
        };
        joined.fits(rect)
    };
    let taken = arrangements(own, panes.len(), panes.index())
        .find(fits)
        .unwrap_or(alone);
    (taken, run(taken).to_vec())
}

fn row<'t, L: Tile>(
    panes: &'t Panes<L>,
    own: Axis,
    (area, scales): (Area, Scales),
    rect: Rect,
    floor: Px,
    m: &Measures,
) -> Drawn<'t, L> {
    let (Arrangement { axis, first, len }, needs) = chosen(panes, own, rect, floor, m);
    let within = needs::under(axis, len, floor, m);
    let (band, body) = if len < panes.len() {
        let (band, body) = rect.band(m.row, Edge::Top);
        (Some(band), body)
    } else {
        (None, rect)
    };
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
    let last = len - 1;
    let leasts: Vec<Px> = needs
        .iter()
        .enumerate()
        .map(|(j, need)| {
            let before = if j == 0 { Px(0) } else { other_half };
            let after = if j == last { Px(0) } else { half };
            before + need.least(axis, body) + after
        })
        .collect();
    let places: Vec<Place> = panes.lines().skip(first).take(last).collect();
    let (start, end) = (body.start(axis), body.start(axis) + body.length(axis));
    let asked: Vec<Px> = places.iter().map(|&p| scale.px(p)).collect();
    let stood = stand(&asked, &leasts, start..end);
    let lines: Vec<Stood> = places
        .into_iter()
        .zip(stood)
        .map(|(place, at)| Stood::new(place, at, scale))
        .collect();
    let kids = panes.panes().skip(first).zip(&needs).enumerate();
    let kids = kids.map(|(j, (pane, need))| {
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
        Kid {
            pane,
            least: Size {
                w: need.least(Axis::Across, rect),
                h: need.least(Axis::Down, rect),
            },
            drawn: match pane {
                Pane::Leaf(l) => Drawn {
                    rect,
                    of: Of::Leaf(l),
                },
                Pane::Cross(c) => row(c, own.other(), (area, scales), rect, within, m),
            },
        }
    });
    Drawn {
        rect,
        of: Of::Split(Box::new(Split {
            row: panes,
            first,
            frame: Frame { own, axis, scale },
            band,
            body,
            kids: kids.collect(),
            lines,
        })),
    }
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
    /// go with it (`scaled`).
    fn bound(&self, axis: Axis, way: Way, scaled: bool) -> Px {
        let split = match &self.drawn.of {
            Of::Split(s) if !scaled && s.frame.axis == s.frame.own => s,
            Of::Split(_) | Of::Leaf(_) => {
                let (start, least) = (self.drawn.rect.start(axis), self.least.length(axis));
                return match way {
                    Way::End => start + least,
                    Way::Start => start + self.drawn.rect.length(axis) - least,
                };
            }
        };
        let one = |k: &Kid<'_, L>| k.bound(axis, way, false);
        let ends = |kids: &[Kid<'_, L>]| {
            let bounds = kids.iter().map(one);
            match way {
                Way::End => bounds.max(),
                Way::Start => bounds.min(),
            }
        };
        let last = split.kids.len().saturating_sub(1);
        match (split.frame.axis == axis, way) {
            (false, _) => ends(&split.kids),
            (true, Way::End) => ends(&split.kids[last..]),
            (true, Way::Start) => ends(&split.kids[..1]),
        }
        .unwrap_or(self.drawn.rect.start(axis))
    }
}
