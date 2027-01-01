//! What is seen: a function of the desktop, a rectangle and the pages' declared sizes.

use std::ops::Range;

use super::act::Between;
use super::desktop::{Desktop, Rank, Window};
use super::divider::{Divider, Divides, Drawn, Gaps, Still};
use super::home::chain;
use super::layout::{Cut, Laid, lay, opens};
use super::measures::Measures;
use super::page::{Home, Page};
use super::px::{Axis, Px, Rect, Side, Size};
use super::stretch::Stretch;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture<P> {
    /// The windows in sight, in the tree's order. The one with the focus is always one of them.
    pub windows: Vec<Shown<P>>,
    pub lines: Vec<Divider<P>>,
    /// The pages that are open and not drawn, those of the window left last first.
    pub out: Vec<P>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown<P> {
    pub rect: Rect,
    /// Where the names stand, at its top.
    pub over: Rect,
    /// The chain of the deepest page.
    pub names: Vec<Name<P>>,
    pub pages: Vec<Placed<P>>,
    /// What `Act::Close` names; `None` for the only window, which stays.
    pub close: Option<P>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Name<P> {
    pub page: P,
    pub at: At,
}

/// Where the page of a name is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum At {
    /// Over the page where the window begins: not open in it.
    Over,
    /// Open in the window, and not drawn.
    Waits,
    Drawn,
    /// Drawn, and the page in focus of the desktop.
    Focus,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placed<P> {
    pub page: P,
    pub rect: Rect,
    /// Where the page stands in `rect`: all of it, or a paged one's centred page.
    pub fill: Rect,
}

impl<P: Page> Picture<P> {
    /// Every page that is open, those in sight first.
    pub fn open(&self) -> impl Iterator<Item = &P> {
        let drawn = self.windows.iter().flat_map(|w| &w.pages);
        drawn.map(|p| &p.page).chain(&self.out)
    }
}

#[must_use]
pub fn picture<P: Home>(desktop: &Desktop<P>, size: Size, m: &Measures) -> Picture<P> {
    let mut picture = Picture {
        windows: Vec::new(),
        lines: Vec::new(),
        out: Vec::new(),
    };
    let laid = lay(&desktop.tree, whole(size), m);
    read(&laid, Vec::new(), desktop, m, &mut picture);
    let standing = (0..)
        .zip(desktop.order())
        .flat_map(|(k, _)| desktop.pages(k));
    let drawn: Vec<P> = picture.open().cloned().collect();
    picture.out = standing.filter(|p| !drawn.contains(p)).collect();
    picture
}

pub(crate) fn whole(size: Size) -> Rect {
    Rect {
        x: Px(0),
        y: Px(0),
        w: size.w,
        h: size.h,
    }
}

/// The windows and lines of `laid`. `bars` are the lines around it that are at their ends, at most
/// one at each edge: each window that touches the edge shows the bar, under its names.
fn read<P: Home>(
    laid: &Laid<'_>,
    mut bars: Vec<Divider<P>>,
    desktop: &Desktop<P>,
    m: &Measures,
    out: &mut Picture<P>,
) {
    match laid {
        Laid::Window(rank, rect) => window(desktop, *rank, *rect, bars, m, out),
        Laid::Both { cut, at, sides } => {
            let tight = m.tight.length(cut.axis);
            let (before, after) = m.divider.halves();
            let still = [
                stills(desktop, &sides.0, cut.axis, Side::Second),
                stills(desktop, &sides.1, cut.axis, Side::First),
            ];
            out.lines.push(Divider {
                rect: cut.rect.part(cut.axis, *at - before, *at + after),
                axis: cut.axis,
                line: between(desktop, cut),
                drawn: Drawn::Between,
                at: *at,
                range: sides.0.bound(cut.axis, Side::Second, tight) + before
                    ..sides.1.bound(cut.axis, Side::First, tight) - after,
                room: cut.rect.start(cut.axis)..cut.rect.end(cut.axis),
                still: still.concat(),
                gaps: gaps(m, cut.axis),
            });
            let but = |side: Side| {
                let others = bars.iter().filter(|b| !b.is_at(cut.axis, side));
                others.cloned().collect()
            };
            read(&sides.0, but(Side::Second), desktop, m, out);
            read(&sides.1, but(Side::First), desktop, m, out);
        }
        Laid::One { cut, waits, shown } => {
            if opens(cut.rect, cut.axis, m) {
                bars.retain(|b| !b.is_at(cut.axis, *waits));
                bars.push(bar(Bar {
                    axis: cut.axis,
                    waits: *waits,
                    line: between(desktop, cut),
                    room: cut.rect.start(cut.axis)..cut.rect.end(cut.axis),
                    sides: cut.rect.start(cut.axis)..cut.rect.end(cut.axis),
                    still: stills(desktop, shown, cut.axis, *waits),
                    m,
                }));
            }
            read(shown, bars, desktop, m, out);
        }
    }
}

/// The line of a split, named by the windows nearest to it.
fn between<P: Home>(desktop: &Desktop<P>, cut: &Cut<'_>) -> Between<P> {
    let page = |rank: Rank| desktop.window(rank).at.clone();
    Between::Windows {
        first: page(cut.split.first.end(Side::Second)),
        second: page(cut.split.second.end(Side::First)),
    }
}

/// The lines along `axis` in `side` whose room ends at the line on its side `moves`.
fn stills<P: Home>(
    desktop: &Desktop<P>,
    side: &Laid<'_>,
    axis: Axis,
    moves: Side,
) -> Vec<Still<P>> {
    let lines = side.along(axis, moves).into_iter();
    let stills = lines.map(|(cut, at)| Still {
        line: between(desktop, &cut),
        at,
        divides: Divides::Split(cut.rect.start(axis)..cut.rect.end(axis)),
        moves,
    });
    stills.collect()
}

pub(crate) fn gaps(m: &Measures, axis: Axis) -> Gaps {
    Gaps {
        divider: m.divider,
        tight: m.tight.length(axis),
    }
}

pub(crate) struct Bar<'m, P> {
    pub axis: Axis,
    pub waits: Side,
    pub line: Between<P>,
    pub room: Range<Px>,
    /// What the two sides and the gap between them have.
    pub sides: Range<Px>,
    pub still: Vec<Still<P>>,
    pub m: &'m Measures,
}

/// The grey bar of a line at its end. Each window that shows it says where.
pub(crate) fn bar<P>(bar: Bar<'_, P>) -> Divider<P> {
    let tight = bar.m.tight.length(bar.axis);
    let (before, after) = bar.m.divider.halves();
    let at = match bar.waits {
        Side::First => bar.room.start,
        Side::Second => bar.room.end,
    };
    let mut range = bar.sides.start + tight + before..bar.sides.end - tight - after;
    // Only the pixel that `ROUNDED` allows is left: each side misses half of it.
    if range.start > range.end {
        let between = Px(range.start.0.midpoint(range.end.0));
        range = between..between;
    }
    Divider {
        rect: whole(Size { w: Px(0), h: Px(0) }),
        axis: bar.axis,
        line: bar.line,
        drawn: Drawn::Waits(bar.waits),
        at,
        range,
        room: bar.room,
        still: bar.still,
        gaps: gaps(bar.m, bar.axis),
    }
}

fn window<P: Home>(
    desktop: &Desktop<P>,
    rank: Rank,
    rect: Rect,
    bars: Vec<Divider<P>>,
    m: &Measures,
    out: &mut Picture<P>,
) {
    let pages = desktop.pages(rank);
    let Window { at: focus, above } = desktop.window(rank);
    let (over, body) = rect.strip(Axis::Down, Side::First, m.names);
    let way = pages.last().map_or(Vec::new(), chain);
    let begin = way.len() - pages.len();
    let stretch = Stretch {
        desktop,
        focus: usize::from(*above),
        pages,
        axis: body.longer(),
        m,
    };
    let (placed, lines) = stretch.drawn(body, bars);
    out.lines.extend(lines);
    let names = way.into_iter().enumerate().map(|(i, page)| {
        let at = if i < begin {
            At::Over
        } else if rank == 0 && page == *focus {
            At::Focus
        } else if placed.iter().any(|p| p.page == page) {
            At::Drawn
        } else {
            At::Waits
        };
        Name { page, at }
    });
    out.windows.push(Shown {
        rect,
        over,
        names: names.collect(),
        pages: placed,
        close: (!desktop.left.is_empty()).then(|| focus.clone()),
    });
}
