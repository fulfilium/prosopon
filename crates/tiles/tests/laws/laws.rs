//! The laws of the layout, each over runs of acts, measures and viewports on generated trees of
//! any shape.

use std::cell::Cell;

use proptest::prelude::*;
use proptest::test_runner::{FileFailurePersistence, TestRunner};
use tiles::{
    Act, Address, Axis, Beside, Entry, Fit, Home, Leaf, Measures, Node, Page, Part, Pin, Policy,
    Px, Shape, Share, Tiles, Tree, Viewport, act, arrange, entry, follow, parse, print,
};

use super::check::{
    axis_of, beside, bounds, covers, drawn, extent, floor_at, given, holds, inside, least_of,
    nothing_between, other, pieces, region, screen,
};
use super::page::Pg;
use super::runs::{Made, ids, measures, named_apart, page, run, states, viewport};

/// The count a law over runs affords in the suite; `PROPTEST_CASES` raises it for one run. A
/// failing seed is kept beside this file.
pub(super) fn cases(n: u32) -> ProptestConfig {
    let n = std::env::var("PROPTEST_CASES")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(n);
    ProptestConfig {
        failure_persistence: Some(Box::new(FileFailurePersistence::WithSource(
            "proptest-regressions",
        ))),
        ..ProptestConfig::with_cases(n)
    }
}

fn workspaces(t: &Tiles<Pg>) -> Vec<Vec<&Leaf<Pg>>> {
    t.root().parts().map(|p| p.tree.leaves()).collect()
}

fn pages(t: &Tiles<Pg>) -> Node<&Pg> {
    t.root().map(&Leaf::page)
}

/// Every node of the tree with its place, each child's index from the root down.
fn nodes<'t>(
    n: &'t Node<Leaf<Pg>>,
    path: &mut Vec<usize>,
    out: &mut Vec<(&'t Node<Leaf<Pg>>, Vec<usize>)>,
) {
    out.push((n, path.clone()));
    for (i, p) in n.parts().enumerate() {
        if let Tree::Node(c) = &p.tree {
            path.push(i);
            nodes(c, path, out);
            path.pop();
        }
    }
}

pub(super) fn all_nodes(t: &Tiles<Pg>) -> Vec<(&Node<Leaf<Pg>>, Vec<usize>)> {
    let mut out = Vec::new();
    nodes(t.root(), &mut Vec::new(), &mut out);
    out
}

proptest! {
    #![proptest_config(cases(256))]

    /// The tiles, the dividers and the rows cover the viewport exactly, with no overlap, and each
    /// drawn leaf is drawn once; a paged leaf's page stands inside its tile.
    #[test]
    fn arrange_covers_the_viewport_exactly((home, m, first, steps) in run()) {
        for (_, _, t, at) in states(home, first, &steps) {
            let a = arrange(&t, at, &m);
            prop_assert_eq!(covers(&pieces(&a), screen(at)), Ok(()));
            prop_assert_eq!(drawn(&a).len(), a.tiles.len());
            for p in &a.tiles {
                prop_assert!(inside(p.fill, p.rect));
            }
        }
    }

    /// Every tile and every crumb below the root's row carries the page of the leaf it names.
    #[test]
    fn every_tile_and_crumb_carries_its_leafs_page((home, m, first, steps) in run()) {
        for (_, _, t, at) in states(home, first, &steps) {
            let a = arrange(&t, at, &m);
            for p in &a.tiles {
                prop_assert_eq!(t.page(p.id), Some(&p.page));
            }
            for c in a.rows.iter().filter(|r| !r.node.is_empty()).flat_map(|r| r.shown.iter().chain(&r.more)) {
                prop_assert_eq!(t.page(c.to), Some(&c.page));
            }
        }
    }

    /// The drawn region is a rectangle, and no leaf behind stands between two drawn leaves.
    #[test]
    fn the_drawn_region_is_a_rectangle_with_nothing_behind_between((home, m, first, steps) in run()) {
        for (_, _, t, at) in states(home, first, &steps) {
            let a = arrange(&t, at, &m);
            prop_assert_eq!(region(&a), Ok(()));
            prop_assert_eq!(nothing_between(t.root(), &a), Ok(()));
        }
    }

    /// The focused leaf is drawn on every viewport.
    #[test]
    fn the_focused_leaf_is_drawn((home, m, first, steps) in run(), more in prop::collection::vec(viewport(), 1..4)) {
        for (_, _, t, at) in states(home, first, &steps) {
            for v in more.iter().chain([&at]) {
                prop_assert!(drawn(&arrange(&t, *v, &m)).contains(&t.focused().id()));
            }
        }
    }

    /// Focusing any leaf, then arranging, draws it.
    #[test]
    fn every_leaf_is_reachable((home, m, first, steps) in run()) {
        for (_, _, t, at) in states(home, first, &steps) {
            for id in ids(&t) {
                let focused = act(t.clone(), Act::Focus(id));
                prop_assert!(drawn(&arrange(&focused, at, &m)).contains(&id));
            }
        }
    }

    /// Every drawn tile is at least its page's least width and height, but a focused leaf drawn
    /// alone, which takes what the viewport gives.
    #[test]
    fn every_drawn_tile_has_its_least_size_but_a_focused_leaf_alone((home, m, first, steps) in run()) {
        for (_, _, t, at) in states(home, first, &steps) {
            let a = arrange(&t, at, &m);
            if a.tiles.len() == 1 {
                continue;
            }
            for p in &a.tiles {
                let (w, h) = least_of(&p.page, Px(0));
                prop_assert!(u64::from(p.rect.w.0) >= w && u64::from(p.rect.h.0) >= h, "{:?} under {}x{}", p.rect, w, h);
            }
        }
    }

    /// Every drawn flowing page under a node whose children are stacked is at least `tall` high.
    #[test]
    fn every_stacked_child_is_at_least_tall((home, m, first, steps) in run()) {
        for (_, _, t, at) in states(home, first, &steps) {
            let a = arrange(&t, at, &m);
            let lit = drawn(&a);
            for (n, _) in all_nodes(&t) {
                let kids: Vec<_> = n.parts().filter(|p| holds(&p.tree, &lit)).collect();
                if kids.len() < 2 || axis_of(&a, n) != Axis::Down {
                    continue;
                }
                for l in kids.iter().flat_map(|p| p.tree.leaves()) {
                    for p in a.tiles.iter().filter(|p| p.id == l.id() && matches!(p.page.shape(), Shape::Flows { .. })) {
                        prop_assert!(p.rect.h >= m.tall, "{:?} under {:?}", p.rect, m.tall);
                    }
                }
            }
        }
    }

    /// The least height takes no page away from pages that stand side by side: what a node of
    /// pages draws side by side without it, it draws with it. Leaving one out would give no page
    /// more height.
    #[test]
    fn the_least_height_leaves_out_no_page_that_stands_side_by_side(
        pages in prop::collection::vec(page(), 2..5),
        focus in any::<prop::sample::Index>(),
        at in viewport(),
        m in measures(),
    ) {
        let parts = pages.into_iter().map(|p| Part::new(Share::ONE, Tree::Leaf(p)));
        let parts = named_apart(parts.collect());
        let focus = focus.index(parts.len());
        let mut parts = parts.into_iter();
        let first = parts.next().expect("a page");
        let node = Node::new(Axis::Across, Fit::Fits, first, parts.collect(), focus);
        let t = Tiles::new(node, Policy::default()).expect("pages of one node");
        let without = arrange(&t, at, &Measures { tall: Px(0), ..m });
        if without.tiles.len() < 2 || axis_of(&without, t.root()) == Axis::Across {
            let with = arrange(&t, at, &m);
            if without.tiles.len() > 1 {
                prop_assert_eq!(drawn(&with), drawn(&without));
                prop_assert_eq!(axis_of(&with, t.root()), Axis::Across);
            }
        }
    }

    /// A node takes the first of its arrangements whose children are all drawn whole in its
    /// rectangle, and its focused child alone when none does: all of them on its axis, else on
    /// the other; else as many as fit beside a row, on its axis if they can. A `Never` node takes
    /// its focused child.
    #[test]
    fn a_node_takes_the_first_arrangement_that_fits((home, m, first, steps) in run()) {
        for (_, _, t, at) in states(home, first, &steps) {
            let a = arrange(&t, at, &m);
            let lit = drawn(&a);
            for (n, path) in all_nodes(&t) {
                let tree = Tree::Node(n.clone());
                if !holds(&tree, &lit) {
                    continue;
                }
                let shown: Vec<usize> = n.parts().enumerate().filter(|(_, p)| holds(&p.tree, &lit)).map(|(i, _)| i).collect();
                if n.fit == Fit::Never || n.len() == 1 {
                    prop_assert_eq!(shown, vec![n.index()]);
                    continue;
                }
                let rect = if path.is_empty() { screen(at) } else { given(&a, &tree, &path).expect("a drawn node has a rectangle") };
                let parts: Vec<_> = n.parts().map(|p| &p.tree).collect();
                let fits = |k: usize, axis| {
                    let row = if k < parts.len() { u64::from(m.row.0) } else { 0 };
                    (0..=parts.len() - k)
                        .filter(|&s| s <= n.index() && n.index() < s + k)
                        .any(|s| beside(&parts[s..s + k], axis, floor_at(&a, t.root(), &path, &m), &m).into_iter().any(|(w, h)| w <= u64::from(rect.w.0) && h + row <= u64::from(rect.h.0)))
                };
                let chosen = (2..=parts.len())
                    .rev()
                    .flat_map(|k| [(k, n.axis), (k, other(n.axis))])
                    .find(|&(k, axis)| fits(k, axis));
                if let Some((k, axis)) = chosen {
                    prop_assert_eq!((shown.len(), axis_of(&a, n)), (k, axis), "{:?}", path);
                } else {
                    prop_assert_eq!(shown, vec![n.index()], "{:?}", path);
                }
            }
        }
    }

    /// A larger viewport never draws fewer children of a node drawn on both.
    #[test]
    fn a_larger_viewport_never_shows_fewer_children((home, m, first, steps) in run(), dw in 0u32..1600, dh in 0u32..1600) {
        for (_, _, t, at) in states(home, first, &steps) {
            let larger = Viewport { w: Px(at.w.0 + dw), h: Px(at.h.0 + dh) };
            let lit = drawn(&arrange(&t, at, &m));
            let more = drawn(&arrange(&t, larger, &m));
            for (n, _) in all_nodes(&t) {
                let count = |lit| n.parts().filter(|p| holds(&p.tree, lit)).count();
                prop_assert!(count(&more) == 0 || count(&more) >= count(&lit), "{} at {:?}, {} at {:?}", count(&lit), at, count(&more), larger);
            }
        }
    }

    /// Where no least size binds, each drawn child of a node gets its share of the node's length,
    /// to the pixel.
    #[test]
    fn lengths_follow_the_shares_where_no_least_binds((home, m, first, steps) in run()) {
        for (_, _, t, at) in states(home, first, &steps) {
            let a = arrange(&t, at, &m);
            let lit = drawn(&a);
            for (n, path) in all_nodes(&t) {
                let kids: Vec<(usize, &Tree<Leaf<Pg>>, Share)> = n.parts().enumerate().filter(|(_, p)| holds(&p.tree, &lit)).map(|(i, p)| (i, &p.tree, p.share)).collect();
                if kids.len() < 2 {
                    continue;
                }
                let axis = axis_of(&a, n);
                let along = |r: tiles::Rect, e: (u64, u64)| match axis {
                    tiles::Axis::Across => (u64::from(r.w.0), e.0),
                    tiles::Axis::Down => (u64::from(r.h.0), e.1),
                };
                let mut lens = Vec::new();
                for (i, tree, s) in &kids {
                    let mut at_child = path.clone();
                    at_child.push(*i);
                    let r = given(&a, tree, &at_child).expect("a drawn child has a rectangle");
                    let (len, least) = along(r, extent(tree, &a, floor_at(&a, t.root(), &at_child, &m), &m));
                    lens.push((len, least, u64::from(s.weight())));
                }
                let total: u64 = lens.iter().map(|l| l.0).sum();
                let shares: u64 = lens.iter().map(|l| l.2).sum();
                if lens.iter().all(|&(_, least, s)| total * s >= least * shares) {
                    for &(len, _, s) in &lens {
                        prop_assert!((len * shares).abs_diff(total * s) < shares, "{} of {} at share {}/{}", len, total, s, shares);
                    }
                }
            }
        }
    }

    /// A tile `Opens::Beside` exactly when opening, from it, a page of the shape it declares that
    /// its workspace does not show, and of another kind than the leaf the open is made from,
    /// draws the tile and that page together.
    #[test]
    fn opens_says_whether_an_open_from_the_tile_is_drawn_beside_it((home, m, first, steps) in run()) {
        for (_, _, t, at) in states(home, first, &steps) {
            for p in arrange(&t, at, &m).tiles {
                let page = p.page.clone();
                let from = act(t.clone(), Act::Focus(p.id));
                // A page the workspace shows already is focused, not opened; one of the kind of the
                // free leaf a pinned tile opens from replaces that leaf.
                if from.root().focus.tree.leaves().iter().any(|l| *l.page() == page.opened()) {
                    continue;
                }
                let origin = match page.pin() {
                    Pin::Pinned => super::dock::before_end(&from).and_then(|id| from.page(id)),
                    Pin::Free => None,
                };
                if origin.is_some_and(|o| o.kind() == page.opened().kind()) {
                    continue;
                }
                let opened = follow(from.clone(), page.opened());
                let before = ids(&from);
                let new = ids(&opened).into_iter().find(|id| !before.contains(id));
                let lit = drawn(&arrange(&opened, at, &m));
                let together = lit.contains(&p.id) && new.is_some_and(|id| lit.contains(&id));
                prop_assert_eq!(p.opens == tiles::Opens::Beside, together);
            }
        }
    }

    /// An open of a free page keeps every workspace's pinned leaves; an open of a pinned page of
    /// another kind makes it the focused workspace's end, focused, and leaves the other
    /// workspaces as they were.
    #[test]
    fn an_open_keeps_the_pinned_leaves((home, _m, first, steps) in run(), p in page()) {
        for (_, _, t, _) in states(home, first, &steps) {
            let opened = follow(t.clone(), p.clone());
            let pinned = |ls: &[&Leaf<Pg>]| ls.iter().filter(|l| l.page().pin() == Pin::Pinned).map(|l| l.id()).collect::<Vec<_>>();
            let w = t.root().index();
            match p.pin() {
                Pin::Free => for (was, now) in workspaces(&t).iter().zip(workspaces(&opened)) {
                    prop_assert_eq!(pinned(was), pinned(&now));
                },
                Pin::Pinned if t.focused().page().kind() != p.kind() => {
                    let now = workspaces(&opened);
                    prop_assert_eq!(now[w].last().map(|l| l.page()), Some(&p));
                    prop_assert_eq!(opened.focused().page(), &p);
                    for (i, (was, now)) in workspaces(&t).iter().zip(&now).enumerate() {
                        if i != w {
                            prop_assert_eq!(was, now);
                        }
                    }
                }
                Pin::Pinned => {}
            }
        }
    }

    /// A workspace of one leaf arranges to one rectangle: the viewport less the root's row,
    /// with no divider and no row of its own.
    #[test]
    fn a_workspace_of_one_leaf_is_one_rectangle_under_the_bar((home, m, first, steps) in run()) {
        for (_, _, t, at) in states(home, first, &steps) {
            let Tree::Leaf(leaf) = &t.root().focus.tree else { continue };
            if t.root().fit == Fit::Fits {
                continue;
            }
            let a = arrange(&t, at, &m);
            let bar = usize::from(t.root().len() > 1);
            prop_assert_eq!(a.tiles.len(), 1);
            prop_assert_eq!(a.tiles[0].id, leaf.id());
            prop_assert!(a.dividers.is_empty());
            prop_assert_eq!(a.rows.len(), bar);
            prop_assert!(a.rows.iter().all(|r| r.node.is_empty()));
            let row = u32::try_from(bar).unwrap_or(1) * m.row.0.min(at.h.0);
            prop_assert_eq!(a.tiles[0].rect.h.0 + row, at.h.0);
            prop_assert_eq!(bounds(&a).map(|b| b.w), Some(at.w));
        }
    }

    /// `parse(print(t))` is `t`, with fresh ids.
    #[test]
    fn the_address_round_trips((home, _m, first, steps) in run()) {
        for (_, _, t, _) in states(home, first, &steps) {
            let s = print(&t);
            let back = parse(&s, &t);
            prop_assert_eq!(pages(&back), pages(&t), "{}", s);
            prop_assert_eq!(print(&back), s);
            let old = ids(&t);
            prop_assert!(ids(&back).iter().all(|id| !old.contains(id)));
        }
    }

    /// A history takes a focus as the entry read again only where the leaf it moves to was drawn
    /// before, a resize and a tree against itself the same way, and a tile that comes as a new entry.
    #[test]
    fn a_history_takes_a_move_by_what_comes_into_view((home, m, first, steps) in run()) {
        for (before, made, after, at) in states(home, first, &steps) {
            prop_assert_eq!(entry(&after, &after, at, &m), Entry::Replace);
            let took = entry(&before, &after, at, &m);
            match made {
                Some(Made::Act(Act::Focus(_))) => {
                    let seen = arrange(&before, at, &m).tiles.iter().any(|t| t.id == after.focused().id());
                    prop_assert_eq!(took == Entry::Replace, seen);
                }
                Some(Made::Act(Act::Move(_) | Act::Put { .. })) if took == Entry::Replace => {
                    prop_assert!(arrange(&before, at, &m).tiles.iter().any(|t| t.id == after.focused().id()));
                }
                Some(Made::Act(Act::Resize { .. })) => prop_assert_eq!(took, Entry::Replace),
                _ => {}
            }
            if ids(&after).len() > ids(&before).len() {
                prop_assert_eq!(took, Entry::Push);
            }
        }
    }

    /// Every act keeps the tree well formed: the root's shape the home's, two children below the
    /// root, at most the policy's `most` free tiles a workspace, a pinned leaf only as its workspace's end. Closing
    /// a workspace's last tile changes nothing.
    #[test]
    fn every_act_keeps_the_tree_well_formed((home, _m, first, steps) in run()) {
        for (_, _, t, _) in states(home, first, &steps) {
            prop_assert_eq!(t.check(), Ok(()));
            if let Tree::Leaf(_) = &t.root().focus.tree {
                prop_assert_eq!(act(t.clone(), Act::Close), t.clone());
            }
        }
    }
}

/// An open of one page, which inserted a tile beside a free leaf, then `Close`, gives the tree
/// back, the pinned ends let go on both sides; an open that opens a chain first (`follow`) is
/// left out. The law reaches its assertion in at least a third of the opens made where the
/// policy's bound leaves the workspace room for one more tile.
#[test]
fn open_then_close_is_the_identity_where_the_open_inserted() {
    let config = cases(256);
    let total = config.cases;
    let mut runner = TestRunner::new(config);
    let reached = Cell::new(0u32);
    let tried = Cell::new(0u32);
    let free = prop_oneof![
        Just(super::page::Kind::List),
        Just(super::page::Kind::Column),
        Just(super::page::Kind::Slide)
    ];
    let open = (free, 0u8..4).prop_map(|(k, n)| super::page::pg(k, n));
    let result = runner.run(&(run(), open), |((home, _m, first, steps), p)| {
        for (_, _, t, _) in states(home, first, &steps) {
            if t.focused().page().pin() == Pin::Pinned
                || t.focused().page().kind() == p.kind()
                || chained(&p, t.focused().page())
            {
                continue;
            }
            let free = workspaces(&t)[t.root().index()]
                .iter()
                .filter(|l| l.page().pin() == Pin::Free)
                .count();
            if free >= usize::from(t.policy().most().get()) {
                continue;
            }
            tried.set(tried.get() + 1);
            let opened = follow(t.clone(), p.clone());
            let w = t.root().index();
            if workspaces(&opened)[w].len() == workspaces(&t)[w].len() + 1 {
                reached.set(reached.get() + 1);
                let closed = act(opened, Act::Close);
                // Beside a held page the close is the one made without it, which drops a share a
                // page left alone beside it had: the trees agree without their held pages.
                let (a, b) = (act(closed, Act::Release), act(t.clone(), Act::Release));
                prop_assert_eq!(pages(&a), pages(&b));
            }
        }
        Ok(())
    });
    result.expect("open then close is the identity");
    let (reached, tried) = (reached.get(), tried.get());
    eprintln!(
        "open then close: {reached} of {tried} opens from a free leaf inserted, over {total} runs"
    );
    assert!(reached * 3 >= tried, "{reached} of {tried}");
}

proptest! {
    /// `parse` answers a well-formed tree for any string: grammar characters, escapes, and
    /// thousands of nested nodes among them.
    #[test]
    fn parse_answers_a_well_formed_tree_for_any_string(
        (home, policy) in super::runs::home(),
        s in prop_oneof![
            "[|!()'*,~%:0-9a-z/ -]{0,60}",
            ".{0,40}",
            (1usize..5000, "[|-]", "[!]?").prop_map(|(n, a, f)| format!("list/0~|!({}", format!("{a}{f}(").repeat(n))),
            (1usize..3000).prop_map(|n| format!("list/0~|!({}*{}", "|(a,".repeat(n), ")".repeat(n + 1))),
        ],
    ) {
        let t = Tiles::new(home, policy).expect("the generated home is well formed");
        let back = parse(&s, &t);
        prop_assert_eq!(back.check(), Ok(()));
        prop_assert_eq!(print(&parse(&print(&back), &back)), print(&back));
    }
}

/// Whether an open of `p` from `from` opens pages of `p`'s `home` chain before it: `from` is on
/// the chain past its first page.
fn chained(p: &super::page::Pg, from: &super::page::Pg) -> bool {
    let mut at = p.home();
    let mut first = true;
    while at != *p {
        if at == *from {
            return !first;
        }
        let next = at.home();
        if next == at {
            return false;
        }
        at = next;
        first = false;
    }
    false
}

/// The tree with every share One: what a resize may not change.
fn unshared(n: &Node<Leaf<Pg>>) -> Node<Leaf<Pg>> {
    let part = |p: &tiles::Part<Leaf<Pg>>| tiles::Part {
        share: Share::ONE,
        tree: match &p.tree {
            Tree::Leaf(l) => Tree::Leaf(l.clone()),
            Tree::Node(c) => Tree::Node(unshared(c)),
        },
    };
    Node {
        axis: n.axis,
        fit: n.fit,
        before: n.before.iter().map(part).collect(),
        focus: Box::new(part(&n.focus)),
        after: n.after.iter().map(part).collect(),
    }
}

proptest! {
    #![proptest_config(cases(256))]

    /// A resize changes nothing but shares, and twice is once.
    #[test]
    fn a_resize_changes_only_shares_and_twice_is_once((home, _m, first, steps) in run()) {
        for (was, a, now, _) in states(home, first, &steps) {
            if let Some(Made::Act(r @ Act::Resize { .. })) = a {
                prop_assert_eq!(unshared(now.root()), unshared(was.root()));
                prop_assert_eq!(&act(now.clone(), r), &now);
            }
        }
    }

    /// Every divider stands at its stop `now`, and its stops stand in order along its axis. A
    /// resize to a stop puts the divider at the stop's place and gives every drawn tile its least
    /// size, the same tiles drawn.
    #[test]
    fn a_resize_to_a_stop_puts_the_divider_there((home, m, first, steps) in run()) {
        for (_, _, t, at) in states(home, first, &steps) {
            let a = arrange(&t, at, &m);
            for d in &a.dividers {
                let along = |r: tiles::Rect| match d.axis {
                    tiles::Axis::Across => r.x,
                    tiles::Axis::Down => r.y,
                };
                prop_assert_eq!(d.stops.get(d.now).map(|s| s.at), Some(along(d.rect)));
                prop_assert!(d.stops.windows(2).all(|w| w[0].at < w[1].at));
                for s in &d.stops {
                    let moved = act(t.clone(), Act::Resize { before: d.before, after: d.after, shares: s.shares });
                    let b = arrange(&moved, at, &m);
                    let line = b.dividers.iter().find(|e| (e.before, e.after) == (d.before, d.after));
                    prop_assert_eq!(line.map(|e| along(e.rect)), Some(s.at));
                    prop_assert_eq!(drawn(&b), drawn(&a));
                    if b.tiles.len() > 1 {
                        for p in &b.tiles {
                            let (w, h) = least_of(&p.page, Px(0));
                            prop_assert!(u64::from(p.rect.w.0) >= w && u64::from(p.rect.h.0) >= h);
                        }
                    }
                }
            }
        }
    }
}

proptest! {
    #![proptest_config(cases(256))]

    /// A follow of a page the focused workspace shows, a pinned page with a chain aside, focuses
    /// the first tile showing it and moves nothing else, so it never puts a page in a workspace
    /// twice.
    #[test]
    fn an_open_of_a_page_shown_focuses_it((home, _m, first, steps) in run(), i in any::<prop::sample::Index>()) {
        for (_, _, t, _) in states(home, first, &steps) {
            let shown = t.root().focus.tree.leaves();
            let page = shown[i.index(shown.len())].page();
            // A pinned page's chain opens whether the page shows or not.
            if page.pin() == Pin::Pinned && !chain(page).is_empty() {
                continue;
            }
            let first = shown.iter().find(|l| l.page() == page).map(|l| l.id());
            let opened = follow(t.clone(), page.clone());
            prop_assert_eq!(Some(opened.focused().id()), first);
            prop_assert_eq!(first.map(|id| act(t.clone(), Act::Focus(id))), Some(opened));
        }
    }
}

/// The pages `p` is opened from, nearest first, up to a workspace's home.
fn chain(p: &Pg) -> Vec<Pg> {
    let mut c = Vec::new();
    let mut at = p.clone();
    loop {
        let home = at.home();
        if home == at {
            break;
        }
        c.push(home.clone());
        at = home;
    }
    c
}

proptest! {
    #![proptest_config(cases(256))]

    /// From a workspace that is its chain's end alone, with the chain's pages down to the
    /// focused leaf opened from it, an open of a page not shown is the tree the page's bare
    /// address reads as. Where the policy's bound holds the chain and the page, closed as many
    /// times as it inserted tiles, it gives the tree back.
    #[test]
    fn an_open_from_a_leaf_on_the_chain_is_its_bare_address_and_closes_back(
        lists in 1u8..8,
        p in page(),
        from in 0usize..3,
        policy in super::runs::policy(),
    ) {
        // Workspaces of one list each, the chains' end among them.
        let part = |n: u8| tiles::Part::new(Share::ONE, Tree::Leaf(super::page::pg(super::page::Kind::List, n)));
        let home = Node::new(tiles::Axis::Across, Fit::Never, part(0), (1..lists).map(part).collect(), 0);
        let t = Tiles::new(home, policy).expect("a home of lists is well formed");
        let c = chain(&p);
        let Some(end) = c.last() else {
            return Ok(());
        };
        let Some(ws) = t.root().parts().position(|q| matches!(&q.tree, Tree::Leaf(l) if l.page() == end)) else {
            return Ok(());
        };
        let id = workspaces(&t)[ws][0].id();
        let mut t = act(t, Act::Focus(id));
        for q in c.iter().rev().skip(1).take(from) {
            t = follow(t, q.clone());
        }
        let shown = |t: &Tiles<Pg>| workspaces(t)[ws].iter().map(|l| l.page().clone()).collect::<Vec<_>>();
        if shown(&t).contains(&p) {
            return Ok(());
        }
        let opened = follow(t.clone(), p.clone());
        prop_assert_eq!(shown(&opened), shown(&parse(&p.print(), &t)));
        if usize::from(policy.most().get()) <= c.len() {
            return Ok(());
        }
        let mut closed = opened.clone();
        for _ in 0..shown(&opened).len() - shown(&t).len() {
            closed = act(closed, Act::Close);
        }
        prop_assert_eq!(pages(&closed), pages(&t));
    }
}

/// Under `Beside::Insert`, an open from a free leaf of a free page of another kind that the
/// workspace does not show closes no tile where the policy's bound leaves room: every leaf stays,
/// the page among them. At the bound the page replaces the focused leaf, and every other leaf
/// stays. The law reaches the first case in at least a twentieth of its runs and the second in a
/// thirty-second: about an eighth and a ninth of generated runs reach them, and a floor at the
/// mean fails by chance at the committed count.
#[test]
fn an_open_that_inserts_closes_no_tile() {
    let config = cases(256);
    let total = config.cases;
    let mut runner = TestRunner::new(config);
    let (room, full) = (Cell::new(0u32), Cell::new(0u32));
    let result = runner.run(&(run(), page()), |((home, _m, first, steps), p)| {
        let (mut r, mut f) = (false, false);
        for (_, _, t, _) in states(home, first, &steps) {
            let w = &workspaces(&t)[t.root().index()];
            let free = w.iter().filter(|l| l.page().pin() == Pin::Free).count();
            let from = t.focused().page();
            if t.policy().beside() != Beside::Insert
                || from.pin() == Pin::Pinned
                || from.kind() == p.kind()
                || p.pin() == Pin::Pinned
                || w.iter().any(|l| *l.page() == p)
            {
                continue;
            }
            let opened = act(t.clone(), Act::Open(p.clone()));
            let now = ids(&opened);
            let focused = t.focused().id();
            prop_assert!(
                opened
                    .root()
                    .focus
                    .tree
                    .leaves()
                    .iter()
                    .any(|l| *l.page() == p)
            );
            if free < usize::from(t.policy().most().get()) {
                r = true;
                prop_assert!(ids(&t).iter().all(|id| now.contains(id)));
            } else {
                f = true;
                prop_assert!(!now.contains(&focused));
                prop_assert!(
                    ids(&t)
                        .iter()
                        .filter(|id| **id != focused)
                        .all(|id| now.contains(id))
                );
            }
        }
        room.set(room.get() + u32::from(r));
        full.set(full.get() + u32::from(f));
        Ok(())
    });
    result.expect("an open that inserts closes no tile");
    let (room, full) = (room.get(), full.get());
    eprintln!("an insert: with room in {room} runs, at the bound in {full}, of {total}");
    assert!(
        room * 20 >= total && full * 32 >= total,
        "{room} and {full} of {total}"
    );
}
