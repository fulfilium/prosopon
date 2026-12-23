//! Readings of an arrangement that the laws compare: the rectangle checker, the drawn set, and
//! least sizes computed apart from the module's own.

use std::collections::BTreeSet;

use tiles::{Arranged, Axis, Fit, Id, Leaf, Measures, Node, Page, Px, Rect, Shape, Tree, Viewport};

use super::page::Pg;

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

pub fn holds(tree: &Tree<Leaf<Pg>>, drawn: &BTreeSet<Id>) -> bool {
    tree.leaves().iter().any(|l| drawn.contains(&l.id()))
}

/// The tiles of `tree`'s drawn leaves.
fn tiles_of(a: &Arranged<Pg>, tree: &Tree<Leaf<Pg>>) -> Option<Rect> {
    let ids: BTreeSet<Id> = tree.leaves().iter().map(|l| l.id()).collect();
    let all: Vec<Rect> = a
        .tiles
        .iter()
        .filter(|t| ids.contains(&t.id))
        .map(|t| t.rect)
        .collect();
    bound(&all)
}

/// The axis a node's drawn children stand along; the node's own where fewer than two are drawn.
pub fn axis_of(a: &Arranged<Pg>, n: &Node<Leaf<Pg>>) -> Axis {
    let lit: Vec<Rect> = n.parts().filter_map(|p| tiles_of(a, &p.tree)).collect();
    match lit.as_slice() {
        [first, second, ..] if first.x.0 + first.w.0 <= second.x.0 => Axis::Across,
        [_, _, ..] => Axis::Down,
        [_] | [] => n.axis,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Before,
    After,
}

/// What is drawn of `tree` reaches its edge on `side` of `axis`: no leaf behind stands between
/// it and that edge. The children behind a `Never` node are its crumbs, not tiles, so only its
/// focused child counts.
pub fn full(tree: &Tree<Leaf<Pg>>, axis: Axis, side: Side, a: &Arranged<Pg>) -> bool {
    let drawn = drawn(a);
    match tree {
        Tree::Leaf(l) => drawn.contains(&l.id()),
        Tree::Node(n) if n.fit == Fit::Never => full(&n.focus.tree, axis, side, a),
        Tree::Node(n) => {
            let parts: Vec<_> = n.parts().collect();
            let lit: Vec<usize> = (0..parts.len())
                .filter(|&i| holds(&parts[i].tree, &drawn))
                .collect();
            if axis_of(a, n) == axis {
                let (edge, end) = match side {
                    Side::Before => (lit.first(), 0),
                    Side::After => (lit.last(), parts.len() - 1),
                };
                edge.is_some_and(|&i| i == end && full(&parts[i].tree, axis, side, a))
            } else {
                !lit.is_empty() && lit.iter().all(|&i| full(&parts[i].tree, axis, side, a))
            }
        }
    }
}

/// Each node's drawn children are consecutive, and nothing behind stands between two of them.
pub fn nothing_between(n: &Node<Leaf<Pg>>, a: &Arranged<Pg>) -> Result<(), String> {
    let drawn = drawn(a);
    let parts: Vec<_> = n.parts().collect();
    let lit: Vec<usize> = (0..parts.len())
        .filter(|&i| holds(&parts[i].tree, &drawn))
        .collect();
    if lit.windows(2).any(|w| w[1] != w[0] + 1) {
        return Err(format!("drawn children {lit:?} are not consecutive"));
    }
    if n.fit == Fit::Fits {
        for w in lit.windows(2) {
            let (first, second) = (&parts[w[0]].tree, &parts[w[1]].tree);
            let axis = axis_of(a, n);
            if !full(first, axis, Side::After, a) || !full(second, axis, Side::Before, a) {
                return Err(format!(
                    "a leaf behind stands between children {} and {}",
                    w[0], w[1]
                ));
            }
        }
    }
    for p in parts {
        if let Tree::Node(c) = &p.tree {
            nothing_between(c, a)?;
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

/// The least height of the flowing pages of `len` children on `axis`, under `floor`: a stack
/// asks `tall` of them.
pub fn under(axis: Axis, len: usize, floor: Px, m: &Measures) -> Px {
    if axis == Axis::Down && len > 1 {
        m.tall
    } else {
        floor
    }
}

/// The floor the nodes above the place `path` leave the tree there: `tall` once one of them
/// stacks its drawn children.
pub fn floor_at(a: &Arranged<Pg>, root: &Node<Leaf<Pg>>, path: &[usize], m: &Measures) -> Px {
    let lit = drawn(a);
    let mut floor = Px(0);
    let mut node = root;
    for &i in path {
        let shown = node.parts().filter(|p| holds(&p.tree, &lit)).count();
        floor = under(axis_of(a, node), shown, floor, m);
        if let Some(Tree::Node(next)) = node.parts().nth(i).map(|p| &p.tree) {
            node = next;
        }
    }
    floor
}

/// Every size a tree can be drawn whole at, one for each choice of axes in it: the meaning the
/// module's smallest sizes stand for, stated by trying them all.
pub fn sizes(tree: &Tree<Leaf<Pg>>, floor: Px, m: &Measures) -> Vec<(u64, u64)> {
    match tree {
        Tree::Leaf(l) => vec![least_of(l.page(), floor)],
        Tree::Node(n) if n.fit == Fit::Never => {
            let row = if n.len() > 1 { u64::from(m.row.0) } else { 0 };
            let focus = sizes(&n.focus.tree, floor, m);
            focus.into_iter().map(|(w, h)| (w, h + row)).collect()
        }
        Tree::Node(n) => {
            let kids: Vec<_> = n.parts().map(|p| &p.tree).collect();
            let mut all = beside(&kids, n.axis, floor, m);
            if n.len() > 1 {
                all.extend(beside(&kids, other(n.axis), floor, m));
            }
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

/// Every size the trees can be drawn whole at, one after another on `axis`.
pub fn beside(kids: &[&Tree<Leaf<Pg>>], axis: Axis, floor: Px, m: &Measures) -> Vec<(u64, u64)> {
    let floor = under(axis, kids.len(), floor, m);
    let mut all = vec![Vec::new()];
    for kid in kids {
        let kid = sizes(kid, floor, m);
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

/// The least extent of what is drawn of a tree: its drawn children, and a row where a child is
/// behind.
pub fn extent(
    tree: &Tree<Leaf<Pg>>,
    arranged: &Arranged<Pg>,
    floor: Px,
    m: &Measures,
) -> (u64, u64) {
    match tree {
        Tree::Leaf(l) => least_of(l.page(), floor),
        Tree::Node(n) => {
            let lit = drawn(arranged);
            let drawn: Vec<_> = n.parts().filter(|p| holds(&p.tree, &lit)).collect();
            let inner = under(axis_of(arranged, n), drawn.len(), floor, m);
            let kids: Vec<_> = drawn
                .iter()
                .map(|p| extent(&p.tree, arranged, inner, m))
                .collect();
            let (w, h) = combine(&kids, axis_of(arranged, n), m);
            let row = if kids.len() < n.len() {
                u64::from(m.row.0)
            } else {
                0
            };
            (w, h + row)
        }
    }
}

/// The rectangle a child at `path` was given: around its tiles, and the rows and dividers of
/// its nodes.
pub fn given(a: &Arranged<Pg>, tree: &Tree<Leaf<Pg>>, path: &[usize]) -> Option<Rect> {
    let ids: BTreeSet<Id> = tree.leaves().iter().map(|l| l.id()).collect();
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
