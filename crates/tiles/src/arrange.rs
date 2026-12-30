//! The arrangement: a function of the tiles and the viewport alone.

use super::arranged::{Arranged, At, Crumb, Divider, Opens, Placed, Row};
use super::leaf::{Id, Leaf};
use super::measures::Measures;
use super::open;
use super::page::{Page, Pin, Shape};
use super::panes::Axis;
use super::place::Place;
use super::px::{Rect, Viewport};
use super::tree::Tree;
use super::walk::{Drawn, Frame, Of, Split, halves, walk};
use super::{Tile, Tiles};

/// What `walk` drew, read off: each leaf's tile, the dividers between a row's drawn panes,
/// and a crumb row for each row that leaves a pane behind. A viewport smaller than a leaf's
/// least still draws the leaf, at the viewport's size.
#[must_use]
pub fn arrange<P: Page>(tiles: &Tiles<P>, at: Viewport, m: &Measures) -> Arranged<P> {
    let drawn = walk(&tiles.root.focus, tiles.root.len(), at, m);
    let here = tiles.root.index();
    let workspaces = tiles.root.iter().zip(tiles.homes()).enumerate();
    let crumbs = workspaces.map(|(i, (tree, home))| Crumb {
        to: tree.focused().id(),
        page: home.clone(),
        at: against(i, here, 1),
    });
    let rows = drawn.band.map(|rect| row(crumbs.collect(), rect, m));
    let cx = Cx { tiles, at, m };
    let mut out = Arranged {
        tiles: Vec::new(),
        dividers: Vec::new(),
        rows: rows.into_iter().collect(),
    };
    place(&drawn.workspace, &mut vec![here], &[], &cx, &mut out);
    out
}

struct Cx<'t, 'm, P: Page> {
    tiles: &'t Tiles<P>,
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
            let (before, after) = (s.kids[j].pane.last(), s.kids[j + 1].pane.first());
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

fn place<P: Page>(
    drawn: &Drawn<'_, Leaf<P>>,
    path: &mut Vec<usize>,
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
            });
            return;
        }
        Of::Split(s) => s,
    };
    let axis = s.frame.axis;
    if let Some(band) = s.band {
        let crumbs = s.row.panes().enumerate().map(|(i, p)| Crumb {
            to: p.focused().id(),
            page: p.focused().page().clone(),
            at: against(i, s.first, s.kids.len()),
        });
        out.rows.push(Row {
            node: path.clone(),
            axis,
            ..row(crumbs.collect(), band, m)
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
            node: path.clone(),
            axis,
            before: kid.pane.last().id(),
            after: next.pane.first().id(),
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
        path.push(s.first + j);
        place(&kid.drawn, path, &around, cx, out);
        path.pop();
    }
}

/// Where pane `i` stands against the `len` drawn from `first` on.
fn against(i: usize, first: usize, len: usize) -> At {
    if i < first {
        At::Before
    } else if i < first + len {
        At::Drawn
    } else {
        At::After
    }
}

/// The root's row of `crumbs` in `rect`, which names no row of the tree.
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

/// Whether a page the tile opens would be drawn beside it: the walk over the tree that the open
/// would make, with a ghost of the shape the tile's page opens.
fn opens<P: Page>(cx: &Cx<'_, '_, P>, tile: &Leaf<P>) -> Opens {
    let id = tile.id();
    let tree = cx.tiles.root.focus.map(&Probe::Tile);
    let here = tree.path(&|l| l.id() == Some(id)).unwrap_or_default();
    let ghost = Probe::Ghost(tile.page().opens());
    let policy = cx.tiles.policy;
    // Which tiles are drawn does not depend on where the lines stand.
    let grow = |tree: Tree<_>, ghost| open::beside(tree, ghost, policy.beside(), &|_| Place::START);
    let grown = open::bounded(open::origin(tree.focus(&here)), ghost, policy.bound(), grow);
    let drawn = walk(&grown, cx.tiles.root.len(), cx.at, cx.m).workspace;
    if drawn.leaves().iter().any(|l| l.id() == Some(id)) {
        Opens::Beside
    } else {
        Opens::Over
    }
}

/// A leaf of the tree an open would make: a tile, or the page the open adds.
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
    fn pin(&self) -> Pin {
        match self {
            Probe::Tile(l) => l.page().pin(),
            Probe::Ghost(_) => Pin::Free,
        }
    }
    fn shape(&self) -> Shape {
        match self {
            Probe::Tile(l) => l.page().shape(),
            Probe::Ghost(s) => *s,
        }
    }
}
