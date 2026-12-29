//! The laws of `Act::Put`: a leaf taken from where it stands and put beside another leaf of its
//! workspace.

use std::cell::Cell;

use proptest::prelude::*;
use tiles::{Act, Axis, Dir, Id, Leaf, Page, Pin, Tiles, act};

use super::check::{Part, rows, shape, unlined};
use super::dock::{end, side, without};
use super::laws::cases;
use super::page::Pg;
use super::runs::{Run, dir, ids, run, states};

fn workspace_of(t: &Tiles<Pg>, id: Id) -> Option<usize> {
    t.root()
        .iter()
        .position(|w| w.leaves().iter().any(|l| l.id() == id))
}

fn page_of(t: &Tiles<Pg>, id: Id) -> Option<Pg> {
    t.page(id).cloned()
}

fn pin_of(t: &Tiles<Pg>, id: Id) -> Option<Pin> {
    t.page(id).map(Page::pin)
}

/// The place of the leaf `id` among the panes of the row, where it is one of them.
fn place(parts: &[Part<'_>], id: Id) -> Option<usize> {
    parts
        .iter()
        .position(|p| matches!(p, Part::Leaf(l) if l.id() == id))
}

/// The row that both leaves are panes of: its axis and their places.
fn siblings(t: &Tiles<Pg>, x: Id, at: Id) -> Option<(Axis, usize, usize)> {
    rows(t).into_iter().find_map(|(row, _)| {
        let parts = row.parts();
        Some((row.axis, place(&parts, x)?, place(&parts, at)?))
    })
}

/// The axis of the row that the leaf `id` is a pane of.
fn axis_around(t: &Tiles<Pg>, id: Id) -> Option<Axis> {
    rows(t)
        .into_iter()
        .find_map(|(row, _)| place(&row.parts(), id).map(|_| row.axis))
}

fn pick(t: &Tiles<Pg>, i: prop::sample::Index, j: prop::sample::Index) -> (Id, Id) {
    let ids = ids(t);
    (ids[i.index(ids.len())], ids[j.index(ids.len())])
}

fn axis_of(edge: Dir) -> Axis {
    match edge {
        Dir::Left | Dir::Right => Axis::Across,
        Dir::Up | Dir::Down => Axis::Down,
    }
}

/// Whether the act changes anything: a free leaf, another leaf, the same workspace.
fn moves(t: &Tiles<Pg>, x: Id, at: Id) -> bool {
    x != at && workspace_of(t, x) == workspace_of(t, at) && pin_of(t, x) == Some(Pin::Free)
}

proptest! {
    #![proptest_config(cases(256))]

    /// A put keeps every leaf, its page and its id, and the focused leaf; it moves no
    /// leaf to another workspace and keeps the tree well formed, the pinned ends among it. A leaf
    /// that moves then stands next to `beside` in a row of the edge's axis, on the edge's side,
    /// and before a pinned `beside`. Any other put changes nothing.
    #[test]
    fn a_put_stands_the_leaf_beside_the_other_and_keeps_all_else(
        (home, _m, first, steps) in run(),
        (i, j, edge) in (any::<prop::sample::Index>(), any::<prop::sample::Index>(), dir()),
    ) {
        for (_, _, t, _) in states(home, first, &steps) {
            let (x, at) = pick(&t, i, j);
            let put = act(t.clone(), Act::Put { leaf: x, beside: at, edge });
            prop_assert_eq!(put.check(), Ok(()));
            if !moves(&t, x, at) {
                prop_assert_eq!(&put, &t);
                continue;
            }
            let (mut was, mut now) = (ids(&t), ids(&put));
            was.sort();
            now.sort();
            prop_assert_eq!(was, now);
            for id in ids(&t) {
                prop_assert_eq!(page_of(&put, id), page_of(&t, id));
                prop_assert_eq!(workspace_of(&put, id), workspace_of(&t, id));
            }
            prop_assert_eq!(put.focused().id(), t.focused().id());
            let (axis, here, there) = siblings(&put, x, at).expect("the leaf stands beside the other");
            let before = matches!(edge, Dir::Left | Dir::Up) || pin_of(&t, at) == Some(Pin::Pinned);
            prop_assert_eq!(axis, axis_of(edge));
            prop_assert_eq!(here + usize::from(before), there + usize::from(!before));
        }
    }
}

/// A free leaf that is not the focused pane of a row of three panes or more, with a free
/// neighbour: the leaf, the neighbour, and the edge that puts the leaf back on the neighbour's
/// side of where it stood.
fn neighbour(t: &Tiles<Pg>, which: prop::sample::Index) -> Option<(Id, Id, Dir)> {
    let rows: Vec<_> = rows(t)
        .into_iter()
        .filter(|(row, _)| row.panes.len() >= 3)
        .collect();
    let (row, _) = rows.get(which.index(rows.len().max(1)))?;
    let leaves: Vec<Option<&Leaf<Pg>>> = row
        .parts()
        .into_iter()
        .map(|part| match part {
            Part::Leaf(leaf) => Some(leaf),
            Part::Row(_) => None,
        })
        .collect();
    let free = |leaf: &&Leaf<Pg>| leaf.page().pin() == Pin::Free;
    let (after, before) = match row.axis {
        Axis::Across => (Dir::Right, Dir::Left),
        Axis::Down => (Dir::Down, Dir::Up),
    };
    (0..leaves.len())
        .filter(|&place| place != row.panes.index())
        .find_map(|place| {
            let leaf = leaves[place].filter(free)?;
            let prev = place.checked_sub(1).and_then(|k| leaves[k]).filter(free);
            let next = leaves.get(place + 1).copied().flatten().filter(free);
            match (prev, next) {
                (Some(prev), _) => Some((leaf.id(), prev.id(), after)),
                (None, Some(next)) => Some((leaf.id(), next.id(), before)),
                (None, None) => None,
            }
        })
}

/// A put and a put back: a free leaf that is not a row's focused pane, taken from a row of three
/// panes or more and put beside a free leaf as a sibling (no row is made), goes back beside the
/// neighbour it left, and the tree is the one it was, ids and every row's focus. The lines at the
/// two places are new ones: each put is a close and an open.
#[test]
fn a_put_and_a_put_back_is_the_identity() {
    let config = cases(256);
    let total = config.cases;
    let mut runner = proptest::test_runner::TestRunner::new(config);
    let reached = Cell::new(0u32);
    let strategy = (
        run(),
        any::<prop::sample::Index>(),
        any::<prop::sample::Index>(),
        dir(),
    );
    runner
        .run(
            &strategy,
            |((home, _m, first, steps), k, j, edge): (Run, _, _, _)| {
                let mut any = false;
                for (_, _, t, _) in states(home, first, &steps) {
                    let Some((x, near, back)) = neighbour(&t, k) else {
                        continue;
                    };
                    let frees: Vec<Id> = ids(&t)
                        .into_iter()
                        .filter(|id| *id != x && pin_of(&t, *id) == Some(Pin::Free))
                        .collect();
                    let Some(&at) = frees.get(j.index(frees.len().max(1))) else {
                        continue;
                    };
                    let sibling = axis_around(&t, at) == Some(axis_of(edge));
                    if !sibling {
                        continue;
                    }
                    any = true;
                    let away = act(
                        t.clone(),
                        Act::Put {
                            leaf: x,
                            beside: at,
                            edge,
                        },
                    );
                    let home = act(
                        away,
                        Act::Put {
                            leaf: x,
                            beside: near,
                            edge: back,
                        },
                    );
                    prop_assert_eq!((shape(&home), ids(&home)), (shape(&t), ids(&t)));
                }
                reached.set(reached.get() + u32::from(any));
                Ok(())
            },
        )
        .expect("a put and a put back is the identity");
    eprintln!(
        "a put and a put back: {} of {total} runs compared",
        reached.get()
    );
    // 65 of 256 runs on average, a standard deviation of 7: the floor stands four below.
    assert!(reached.get() >= 36, "{} of {total}", reached.get());
}

/// Erasure for one put: a page held at the end of the focused workspace changes no put of a
/// person's. The put on the tree with the held page, the page then taken away, is the put on the
/// tree without it, but for where the new line stands.
#[test]
fn a_held_page_changes_no_put() {
    let config = cases(256);
    let total = config.cases;
    let mut runner = proptest::test_runner::TestRunner::new(config);
    let reached = Cell::new(0u32);
    let strategy = (
        run(),
        side(),
        any::<prop::sample::Index>(),
        any::<prop::sample::Index>(),
        dir(),
    );
    runner
        .run(
            &strategy,
            |((home, _m, first, steps), held_page, i, j, edge): (Run, _, _, _, _)| {
                let mut any = false;
                for (_, _, t, _) in states(home, first, &steps) {
                    if end(&t).is_some() || t.focused().page().pin() == Pin::Pinned {
                        continue;
                    }
                    let (held, bare) = (
                        act(t.clone(), Act::Hold(held_page.clone())),
                        act(t, Act::Release),
                    );
                    let docked = end(&held)
                        .map(Leaf::id)
                        .expect("a held page stands at the end");
                    let named = ids(&bare);
                    let (leaf, beside) = (named[i.index(named.len())], named[j.index(named.len())]);
                    let put = Act::Put { leaf, beside, edge };
                    any = true;
                    prop_assert_eq!(
                        unlined(without(&act(held, put.clone()), docked)),
                        shape(&act(bare, put))
                    );
                }
                reached.set(reached.get() + u32::from(any));
                Ok(())
            },
        )
        .expect("a held page changes no put");
    eprintln!(
        "a held page, a put: {} of {total} runs compared",
        reached.get()
    );
    assert!(reached.get() * 2 >= total, "{} of {total}", reached.get());
}
