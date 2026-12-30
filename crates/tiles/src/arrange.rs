//! The arrangement: a function of the desk and the viewport alone.

use super::Desk;
use super::Tile;
use super::arranged::{Arranged, At, Crumb, Divider, Opens, Placed, Row, Stands};
use super::home::application;
use super::leaf::{Id, Leaf};
use super::measures::Measures;
use super::open::beside;
use super::page::{Home, Page, Shape};
use super::panes::{Axis, Pane};
use super::place::Place;
use super::px::{Rect, Viewport};
use super::walk::{Drawn, Frame, Of, Slot, Split, halves, walk};

/// What `walk` drew, read off: each leaf's tile, the dividers between a row's drawn panes,
/// and a crumb row for each row that leaves a pane or a page out. A viewport smaller than a leaf's
/// least still draws the leaf, at the viewport's size.
#[must_use]
pub fn arrange<P: Home>(desk: &Desk<P>, at: Viewport, m: &Measures) -> Arranged<P> {
    let mut out = Arranged {
        tiles: Vec::new(),
        dividers: Vec::new(),
        rows: Vec::new(),
    };
    let cx = Cx { desk, at, m };
    place(
        &walk(&desk.panes, at, m),
        &mut Vec::new(),
        &[],
        &cx,
        &mut out,
    );
    out
}

/// Where the application of `page` stands on this viewport.
#[must_use]
pub fn stands<P: Home>(desk: &Desk<P>, page: &P, at: Viewport, m: &Measures) -> Stands {
    let drawn = |desk: &Desk<P>, id: Id| {
        let leaves = walk(&desk.panes, at, m).leaves();
        leaves.iter().any(|l| l.id() == id)
    };
    let focused = desk.focused();
    match desk.shows(page) {
        Some(steps) if steps == desk.panes.here() => Stands::Focused,
        Some(steps) if drawn(desk, desk.panes.clone().focus(&steps).focused().id()) => {
            Stands::Drawn
        }
        Some(_) => Stands::Behind,
        None => {
            let grown = beside(desk.clone(), page);
            if grown.focused().id() != focused.id() && drawn(&grown, focused.id()) {
                Stands::Fits
            } else {
                Stands::Away
            }
        }
    }
}

struct Cx<'t, 'm, P: Page> {
    desk: &'t Desk<P>,
    at: Viewport,
    m: &'m Measures,
}

/// A line drawn away from its place, on the scale of its row, with the place it is drawn at.
type Pushed = (Frame, (Id, Id, Place));

/// Those lines of a row, each with its place in the run.
fn pushed<P: Page>(s: &Split<'_, Leaf<P>>) -> Vec<(usize, Pushed)> {
    s.lines
        .iter()
        .enumerate()
        .filter(|(_, l)| l.place != l.shown)
        .map(|(j, l)| {
            let (before, after) = (s.kids[j].slot.last(), s.kids[j + 1].slot.first());
            let line = (before.id(), after.id(), l.shown);
            (j, (s.frame, line))
        })
        .collect()
}

/// Those lines in the rows of `drawn` that are on the scale of `frame`.
fn pushed_in<P: Page>(drawn: &Drawn<'_, Leaf<P>>, frame: Frame) -> Vec<Pushed> {
    let Of::Split(s) = &drawn.of else {
        return Vec::new();
    };
    let own = pushed(s).into_iter().map(|(_, l)| l);
    let own = own.filter(|(f, _)| *f == frame);
    let inside = s.kids.iter().flat_map(|k| pushed_in(&k.drawn, frame));
    own.chain(inside).collect()
}

fn place<P: Home>(
    drawn: &Drawn<'_, Leaf<P>>,
    steps: &mut Vec<usize>,
    around: &[Pushed],
    cx: &Cx<'_, '_, P>,
    out: &mut Arranged<P>,
) {
    let m = cx.m;
    let s = match &drawn.of {
        Of::Leaf(l) => {
            out.tiles.push(Placed {
                id: l.id(),
                page: l.page().clone(),
                rect: drawn.rect,
                fill: l.page().shape().fill(drawn.rect),
                opens: opens(cx, l),
                closes: None,
            });
            return;
        }
        Of::Split(s) => s,
    };
    let axis = s.frame.axis;
    if let Some(band) = s.band {
        out.rows.push(Row {
            node: steps.clone(),
            axis,
            ..row(crumbs(s), band, m)
        });
    }
    let own = pushed(s);
    let (half, _) = halves(m);
    let start = s.body.start(axis);
    for (j, line) in s.lines.iter().enumerate() {
        let (kid, next) = (&s.kids[j], &s.kids[j + 1]);
        let others = around
            .iter()
            .filter(|(f, _)| *f == s.frame)
            .copied()
            .chain(own.iter().filter(|(k, _)| *k != j).map(|(_, l)| *l))
            .chain(pushed_in(&kid.drawn, s.frame))
            .chain(pushed_in(&next.drawn, s.frame))
            .map(|(_, l)| l);
        out.dividers.push(Divider {
            rect: s.body.cut(axis, line.at - half - start, m.divider),
            node: steps.clone(),
            axis,
            before: kid.slot.last().id(),
            after: next.slot.first().id(),
            at: line.at,
            range: s.range(j, m),
            others: others.collect(),
            scale: s.frame.scale,
            near: half,
        });
    }
    let around: Vec<Pushed> = around
        .iter()
        .copied()
        .chain(own.into_iter().map(|(_, l)| l))
        .collect();
    for (j, kid) in s.kids.iter().enumerate() {
        match kid.slot {
            Slot::Page(_) => place(&kid.drawn, steps, &around, cx, out),
            Slot::Pane(pane) => {
                let head = out.tiles.len();
                steps.push(s.first + j);
                place(&kid.drawn, steps, &around, cx, out);
                steps.pop();
                // A pane in a row is one of two or more, so it can go.
                if let (Pane::Path(path), Some(tile)) = (pane, out.tiles.get_mut(head)) {
                    tile.closes = Some(application(path.first().page()));
                }
            }
        }
    }
}

/// The name of each pane or page of a row, in order: a pane goes by its application. One drawn alone has no crumb row of its own, so
/// in its place stand the names of what is in it.
fn crumbs<P: Home>(s: &Split<'_, Leaf<P>>) -> Vec<Crumb<P>> {
    let alone = match s.kids.as_slice() {
        [kid] => match &kid.drawn.of {
            Of::Split(inner) => Some(inner),
            Of::Leaf(_) => None,
        },
        _ => None,
    };
    let slots = s.slots.iter().enumerate();
    slots
        .flat_map(
            |(i, slot)| match (against(i, s.first, s.kids.len()), alone) {
                (At::Drawn, Some(inner)) => crumbs(inner),
                (at @ (At::Before | At::Drawn | At::After), _) => vec![Crumb {
                    to: slot.focused().id(),
                    page: match slot {
                        Slot::Pane(pane) => application(pane.path().first().page()),
                        Slot::Page(leaf) => leaf.page().clone(),
                    },
                    at,
                }],
            },
        )
        .collect()
}

/// Where slot `i` stands against the `len` drawn from `first` on.
fn against(i: usize, first: usize, len: usize) -> At {
    if i < first {
        At::Before
    } else if i < first + len {
        At::Drawn
    } else {
        At::After
    }
}

/// `crumbs` in `rect`, as many as fit.
fn row<P>(crumbs: Vec<Crumb<P>>, rect: Rect, m: &Measures) -> Row<P> {
    let mut slots = 0;
    let mut room = rect.w;
    while slots < crumbs.len() && m.crumb <= room {
        room = room - m.crumb;
        slots += 1;
    }
    let (shown, more) = if crumbs.len() <= slots {
        (crumbs, Vec::new())
    } else {
        let mut shown = crumbs;
        let more = shown.split_off(slots.saturating_sub(1));
        (shown, more)
    };
    Row {
        rect,
        node: Vec::new(),
        axis: Axis::Across,
        shown,
        more,
    }
}

/// Whether a page the tile opens would be drawn beside it: the walk over the panes that the link
/// would make, with a ghost of the shape the tile's page opens.
fn opens<P: Page>(cx: &Cx<'_, '_, P>, tile: &Leaf<P>) -> Opens {
    let id = tile.id();
    let tree = cx.desk.panes.map(&Probe::Tile);
    let Some((steps, k)) = tree.find(&|l| l.id() == Some(id)) else {
        return Opens::Over;
    };
    let ghost = Probe::Ghost(tile.page().opens());
    let grows = (cx.desk.policy.beside(), cx.desk.policy.bound());
    // Which pages of the path are drawn does not depend on where its own lines stand.
    let with_link = tree.focus(&steps).on_path(&steps, |span, path| {
        path.focus(k).linked(ghost, grows, span, &|_| Place::START)
    });
    if walk(&with_link, cx.at, cx.m)
        .leaves()
        .iter()
        .any(|l| l.id() == Some(id))
    {
        Opens::Beside
    } else {
        Opens::Over
    }
}

/// A leaf of the tree a link would make: a tile, or the page the link adds.
#[derive(Clone)]
enum Probe<'t, P> {
    Tile(&'t Leaf<P>),
    Ghost(Shape),
}

impl<P: Page> Tile for Probe<'_, P> {
    fn id(&self) -> Option<Id> {
        match self {
            Probe::Tile(l) => Some(l.id()),
            Probe::Ghost(_) => None,
        }
    }
    fn shape(&self) -> Shape {
        match self {
            Probe::Tile(l) => l.page().shape(),
            Probe::Ghost(s) => *s,
        }
    }
}
