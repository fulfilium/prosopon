//! The arrangement: a function of the tiles and the viewport alone.

use std::ops::Range;

use super::arranged::{Arranged, At, Crumb, Divider, Opens, Placed, Row, Stop};
use super::leaf::{Id, Leaf};
use super::measures::Measures;
use super::node::{Axis, Node, Share};
use super::open;
use super::page::{Page, Pin, Shape};
use super::policy::Policy;
use super::px::{Px, Rect, Viewport};
use super::walk::{Drawn, Of, lengths, walk};
use super::{Tile, Tiles};

/// What `walk` drew, read off: each leaf's tile, the dividers between a node's drawn children,
/// and a crumb row for each node that leaves a child behind. A viewport smaller than a leaf's
/// least still draws the leaf, at the viewport's size.
#[must_use]
pub fn arrange<P: Page>(tiles: &Tiles<P>, at: Viewport, m: &Measures) -> Arranged<P> {
    let drawn = walk(&tiles.root, at, m);
    let cx = Cx {
        root: &tiles.root,
        homes: tiles.homes().collect(),
        policy: tiles.policy,
        at,
        m,
    };
    let mut out = Arranged {
        tiles: Vec::new(),
        dividers: Vec::new(),
        rows: Vec::new(),
    };
    place(&drawn, &mut Vec::new(), &cx, &mut out);
    out
}

/// A node's drawn children as `place` divides them: the start and length of its body along its
/// axis, and each child's least and share.
struct Split {
    start: Px,
    length: Px,
    kids: Vec<(Px, Share)>,
}

impl Split {
    /// The places of the divider after child `j`: its place now first, then every pair of shares
    /// for it and the child after it that gives no child less than its least; one per place, in
    /// order along the axis, with the index of its place now.
    fn stops(&self, j: usize, now: [Share; 2], d: Px, steps: Share) -> (Vec<Stop>, usize) {
        let mut pairs: Vec<[Share; 2]> = steps
            .up_to()
            .flat_map(|x| steps.up_to().map(move |y| [x, y]))
            .collect();
        pairs.sort_by_key(|p| u32::from(p[0].weight()) + u32::from(p[1].weight()));
        let mut out: Vec<Stop> = Vec::new();
        let mut here = Px(0);
        for (shares, current) in
            std::iter::once((now, true)).chain(pairs.into_iter().map(|p| (p, false)))
        {
            let kids: Vec<(Px, u32)> = self
                .kids
                .iter()
                .enumerate()
                .map(|(k, &(least, share))| {
                    let share = match k {
                        k if k == j => shares[0],
                        k if k == j + 1 => shares[1],
                        _ => share,
                    };
                    (least, u32::from(share.weight()))
                })
                .collect();
            let (sizes, gaps) = lengths(self.length, &kids, d);
            if !current && binds(&sizes, &kids) {
                continue;
            }
            let at = sizes
                .iter()
                .take(j + 1)
                .chain(gaps.iter().take(j))
                .fold(self.start, |a, &l| a + l);
            if current {
                here = at;
            }
            if out.iter().all(|s| s.at != at) {
                out.push(Stop { at, shares });
            }
        }
        out.sort_by_key(|s| s.at);
        let now = out.iter().filter(|s| s.at < here).count();
        (out, now)
    }
}

/// Whether a child's share of the length the children divide is under its least.
fn binds(sizes: &[Px], kids: &[(Px, u32)]) -> bool {
    let inner: u128 = sizes.iter().map(|l| u128::from(l.0)).sum();
    let total: u128 = kids.iter().map(|&(_, w)| u128::from(w)).sum();
    kids.iter()
        .any(|&(least, w)| inner * u128::from(w) < u128::from(least.0) * total)
}

struct Cx<'t, 'm, P> {
    root: &'t Node<Leaf<P>>,
    /// Each workspace's declared home.
    homes: Vec<&'t P>,
    policy: Policy,
    at: Viewport,
    m: &'m Measures,
}

fn place<P: Page>(
    drawn: &Drawn<'_, Leaf<P>>,
    path: &mut Vec<usize>,
    cx: &Cx<'_, '_, P>,
    out: &mut Arranged<P>,
) {
    let m = cx.m;
    match &drawn.of {
        Of::Leaf(l) => out.tiles.push(Placed {
            id: l.id(),
            page: l.page().clone(),
            rect: drawn.rect,
            fill: l.page().shape().fill(drawn.rect),
            opens: opens(cx, l),
        }),
        Of::Split(s) => {
            let (body, axis) = (s.body, s.axis);
            if let Some(band) = s.band {
                let names = match path[..] {
                    [] => cx.homes.clone(),
                    _ => s.node.parts().map(|p| p.tree.focused().page()).collect(),
                };
                out.rows.push(row(
                    s.node,
                    &names,
                    s.first..s.first + s.kids.len(),
                    band,
                    axis,
                    path,
                    m,
                ));
            }
            let split = Split {
                start: body.start(axis),
                length: body.length(axis),
                kids: s.kids.iter().map(|k| (k.least, k.share)).collect(),
            };
            let kids: Vec<_> = s.kids.iter().collect();
            for (j, kid) in kids.iter().enumerate() {
                path.push(s.first + j);
                place(&kid.drawn, path, cx, out);
                path.pop();
                if let Some(next) = kids.get(j + 1) {
                    let at = kid.drawn.rect.start(axis) + kid.drawn.rect.length(axis);
                    let (stops, now) =
                        split.stops(j, [kid.share, next.share], m.divider, cx.policy.steps());
                    out.dividers.push(Divider {
                        rect: body.cut(
                            axis,
                            at - body.start(axis),
                            next.drawn.rect.start(axis) - at,
                        ),
                        node: path.clone(),
                        axis,
                        before: nearest(&kid.drawn, End::Last),
                        after: nearest(&next.drawn, End::First),
                        stops,
                        now,
                    });
                }
            }
        }
    }
}

fn row<P: Clone>(
    node: &Node<Leaf<P>>,
    names: &[&P],
    drawn: Range<usize>,
    rect: Rect,
    axis: Axis,
    path: &[usize],
    m: &Measures,
) -> Row<P> {
    let crumbs: Vec<Crumb<P>> = node
        .parts()
        .zip(names)
        .enumerate()
        .map(|(i, (p, &page))| {
            let at = if i < drawn.start {
                At::Before
            } else if i < drawn.end {
                At::Drawn
            } else {
                At::After
            };
            Crumb {
                to: p.tree.focused().id(),
                page: page.clone(),
                at,
            }
        })
        .collect();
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
        node: path.to_vec(),
        axis,
        shown,
        more,
    }
}

/// Whether a page the tile opens would be drawn beside it: the walk over the tree that the open
/// would make, with a ghost of the shape the tile's page opens.
fn opens<P: Page>(cx: &Cx<'_, '_, P>, tile: &Leaf<P>) -> Opens {
    let id = tile.id();
    let probe = open::origin(open::focus(cx.root.map(&Probe::Tile), id));
    let ghost = Probe::Ghost(tile.page().opens());
    let (most, beside) = (cx.policy.bound(), cx.policy.beside());
    let grown = open::bounded(probe, ghost, most, |root, ghost| {
        open::beside(root, ghost, Share::ONE, beside)
    });
    let beside = walk(&grown, cx.at, cx.m)
        .leaves()
        .iter()
        .any(|l| l.id() == Some(id));
    if beside { Opens::Beside } else { Opens::Over }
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
    fn share(&self) -> Share {
        match self {
            Probe::Tile(l) => l.page().share(),
            Probe::Ghost(_) => Share::ONE,
        }
    }
    fn shape(&self) -> Shape {
        match self {
            Probe::Tile(l) => l.page().shape(),
            Probe::Ghost(s) => *s,
        }
    }
}

#[derive(Clone, Copy)]
enum End {
    First,
    Last,
}

/// The drawn leaf of the child nearest the divider on `end`'s side of it.
fn nearest<P>(drawn: &Drawn<'_, Leaf<P>>, end: End) -> Id {
    match &drawn.of {
        Of::Leaf(l) => l.id(),
        Of::Split(s) => match end {
            End::First => nearest(&s.kids.first().drawn, end),
            End::Last => nearest(&s.kids.last().drawn, end),
        },
    }
}
