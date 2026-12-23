//! The measurement behind the arrangements: how often a node that fits leaves a child out
//! although its other axis would hold every child. It prints a table and asserts nothing:
//! `cargo test -p tiles --test laws measure -- --ignored --nocapture`.

use std::collections::{BTreeSet, HashSet};
use std::fmt::Debug;

use proptest::strategy::{Strategy, ValueTree};
use proptest::test_runner::TestRunner;
use tiles::{
    Act, Arranged, Axis, Fit, Measures, Node, Page, Part, Policy, Px, RootRow, Share, Tiles, Tree,
    Viewport, act, arrange, save,
};

use super::notes::Pane;
use super::page::{Kind, MEASURES, Pg, pg};
use super::runs;

const SIZES: [(&str, u32, u32); 7] = [
    ("phone upright", 390, 844),
    ("phone on its side", 844, 390),
    ("small tablet", 744, 1133),
    ("half a laptop", 720, 900),
    ("half a wide screen", 960, 1080),
    ("laptop", 1440, 900),
    ("wide screen", 2560, 1440),
];

/// The measures of the `prosopon-tiles` demo.
const DESK: Measures = Measures {
    divider: Px(16),
    row: Px(48),
    crumb: Px(0),
    tall: Px(0),
    root_row: RootRow::Top,
};

/// Every tree that at most `depth` acts of `acts`, and a focus on any leaf, make from one page.
fn reached<P: Page + Debug>(home: P, acts: &[Act<P>], depth: usize) -> Vec<Tiles<P>> {
    let home = Node::of(
        Axis::Across,
        Fit::Never,
        Part::new(Share::ONE, Tree::Leaf(home)),
    );
    let start = Tiles::new(home, Policy::default()).expect("one page is a home");
    let mut seen = HashSet::from([format!("{:?}", save(&start))]);
    let mut all = vec![start];
    let mut from = 0;
    for _ in 0..depth {
        let to = all.len();
        for i in from..to {
            let t = all[i].clone();
            let focus = t
                .root()
                .focus
                .tree
                .leaves()
                .into_iter()
                .map(|l| Act::Focus(l.id()))
                .collect::<Vec<_>>();
            for a in acts.iter().cloned().chain(focus) {
                let next = act(t.clone(), a);
                if seen.insert(format!("{:?}", save(&next))) {
                    all.push(next);
                }
            }
        }
        from = to;
    }
    all
}

fn desk() -> Vec<Tiles<Pane>> {
    let acts = [
        Act::Open(Pane::Note(1)),
        Act::Open(Pane::Notes),
        Act::Below(Pane::Note(2)),
        Act::Hold(Pane::Outline),
        Act::Release,
        Act::Close,
    ];
    reached(Pane::Notes, &acts, 4)
}

fn test_pages() -> Vec<Tiles<Pg>> {
    let free = [pg(Kind::List, 1), pg(Kind::Column, 1), pg(Kind::Slide, 1)];
    let acts: Vec<Act<Pg>> = free
        .iter()
        .flat_map(|p| [Act::Open(p.clone()), Act::Below(p.clone())])
        .chain([Act::Hold(pg(Kind::Side, 1)), Act::Release, Act::Close])
        .collect();
    reached(pg(Kind::List, 0), &acts, 4)
}

/// The generator the laws run over: splits of both axes and fits, to any depth its bound allows.
fn generated() -> Vec<Tiles<Pg>> {
    let mut runner = TestRunner::deterministic();
    (0..3000)
        .map(|_| {
            let (home, policy) = runs::home()
                .new_tree(&mut runner)
                .expect("the strategy rejects nothing")
                .current();
            Tiles::new(home, policy).expect("the generated home is well formed")
        })
        .collect()
}

fn at_path<'n, L>(n: &'n Node<L>, path: &[usize]) -> &'n Node<L> {
    match path.split_first() {
        None => n,
        Some((&i, rest)) => match &n.parts().nth(i).expect("a row names a child").tree {
            Tree::Node(c) => at_path(c, rest),
            Tree::Leaf(_) => unreachable!("a row names a node"),
        },
    }
}

fn flipped<L: Clone>(mut n: Node<L>, path: &[usize]) -> Node<L> {
    let Some((&i, rest)) = path.split_first() else {
        n.axis = match n.axis {
            Axis::Across => Axis::Down,
            Axis::Down => Axis::Across,
        };
        return n;
    };
    let at = n.index();
    let part = match i.cmp(&at) {
        std::cmp::Ordering::Less => &mut n.before[i],
        std::cmp::Ordering::Equal => &mut n.focus,
        std::cmp::Ordering::Greater => &mut n.after[i - at - 1],
    };
    let Tree::Node(c) = part.tree.clone() else {
        unreachable!("a row names a node");
    };
    part.tree = Tree::Node(flipped(c, rest));
    n
}

#[derive(Default)]
struct Count {
    layouts: usize,
    short: usize,
    held: usize,
}

/// Where each drawn leaf stands among the tree's leaves, in order.
fn places<P: Page>(tiles: &Tiles<P>, drawn: &Arranged<P>) -> BTreeSet<usize> {
    let leaves: Vec<_> = tiles.root().parts().flat_map(|p| p.tree.leaves()).collect();
    (0..leaves.len())
        .filter(|&i| drawn.tiles.iter().any(|t| t.id == leaves[i].id()))
        .collect()
}

fn count<P: Page + Debug>(tiles: &Tiles<P>, at: Viewport, m: &Measures, c: &mut Count) {
    let drawn = arrange(tiles, at, m);
    let kept = save(tiles);
    let short: Vec<Vec<usize>> = drawn
        .rows
        .iter()
        .map(|r| r.node.clone())
        .filter(|path| at_path(&kept, path).fit == Fit::Fits)
        .collect();
    let held = short.iter().any(|path| {
        let turned = Tiles::new(flipped(kept.clone(), path), tiles.policy())
            .expect("an axis below the root does not unform a tree");
        // Leaves are matched by their place in the tree: two may show the same page.
        let (were, now) = (
            places(tiles, &drawn),
            places(&turned, &arrange(&turned, at, m)),
        );
        let mut from: usize = (0..path.len())
            .flat_map(|d| at_path(&kept, &path[..d]).parts().take(path[d]))
            .map(|part| part.tree.leaves().len())
            .sum();
        let every_child = at_path(&kept, path).parts().all(|part| {
            let child = from..from + part.tree.leaves().len();
            from = child.end;
            child.into_iter().any(|i| now.contains(&i))
        });
        every_child && were.iter().all(|i| now.contains(i))
    });
    c.layouts += 1;
    c.short += usize::from(!short.is_empty());
    c.held += usize::from(held);
}

fn table<P: Page + Debug>(name: &str, trees: &[Tiles<P>], m: &Measures) {
    // A tree whose every workspace is one leaf has no node to arrange.
    let split: Vec<&Tiles<P>> = trees
        .iter()
        .filter(|t| matches!(t.root().focus.tree, Tree::Node(_)))
        .collect();
    println!("\n{name}: {} trees with a split", split.len());
    println!("| window | leaves a child out | the other axis holds them all |");
    println!("|---|---|---|");
    for (size, w, h) in SIZES {
        let mut c = Count::default();
        for t in &split {
            count(t, Viewport { w: Px(w), h: Px(h) }, m, &mut c);
        }
        let pc = |n: usize| (100 * n + c.layouts / 2) / c.layouts;
        println!("| {size} {w}×{h} | {}% | {}% |", pc(c.short), pc(c.held));
    }
}

#[test]
#[ignore = "a measurement, printed"]
fn measure() {
    let desk = desk();
    table("demo desk (its measures, no least height)", &desk, &DESK);
    table(
        "demo desk, least height 320",
        &desk,
        &Measures {
            tall: Px(320),
            ..DESK
        },
    );
    table("test pages, reached in four acts", &test_pages(), &MEASURES);
    table("generated trees", &generated(), &MEASURES);
}
