//! The laws of `Act::Put`: a pane taken from where it stands and put beside another.

use std::cell::Cell;

use proptest::prelude::*;
use tiles::{Act, Axis, Desk, Dir, Id, Leaf, act};

use super::check::{Of, Part, rows, shape};
use super::laws::cases;
use super::page::Pg;
use super::runs::{Run, dir, ids, run, states};

/// The pages of the pane that holds the page `id`.
fn pane_of(t: &Desk<Pg>, id: Id) -> Vec<Id> {
    let paths = t.panes().paths().into_iter();
    let mut panes = paths.map(|p| p.pages().into_iter().map(Leaf::id).collect::<Vec<_>>());
    panes
        .find(|pane| pane.contains(&id))
        .expect("a page of a pane")
}

/// The pages of a pane; none for one that is a row.
type Held = Option<Vec<Id>>;

/// The rows of panes: the axis of each, and its panes, those that are rows left out.
fn panes(t: &Desk<Pg>) -> Vec<(Axis, usize, Vec<Held>)> {
    let ids = |part: Part<'_>| part.leaves().into_iter().map(Leaf::id).collect::<Vec<_>>();
    let pane = |part: Part<'_>| match part {
        Part::Leaf(_) => Some(ids(part)),
        Part::Row(row) => matches!(row.of, Of::Pages(_)).then(|| ids(part)),
    };
    rows(t)
        .into_iter()
        .filter(|(row, _)| matches!(row.of, Of::Panes(_)))
        .map(|(row, _)| {
            let parts = row.parts().into_iter().map(pane);
            (row.axis, row.index(), parts.collect())
        })
        .collect()
}

fn place(parts: &[Held], id: Id) -> Option<usize> {
    let holds = |p: &Held| p.as_ref().is_some_and(|pane| pane.contains(&id));
    parts.iter().position(holds)
}

/// The row that the panes of both pages are in: its axis and their places.
fn siblings(t: &Desk<Pg>, x: Id, at: Id) -> Option<(Axis, usize, usize)> {
    panes(t)
        .into_iter()
        .find_map(|(axis, _, parts)| Some((axis, place(&parts, x)?, place(&parts, at)?)))
}

/// The axis of the row that the pane of the page `id` is in.
fn axis_around(t: &Desk<Pg>, id: Id) -> Option<Axis> {
    panes(t)
        .into_iter()
        .find_map(|(axis, _, parts)| place(&parts, id).map(|_| axis))
}

fn pick(t: &Desk<Pg>, i: prop::sample::Index, j: prop::sample::Index) -> (Id, Id) {
    let ids = ids(t);
    (ids[i.index(ids.len())], ids[j.index(ids.len())])
}

fn axis_of(edge: Dir) -> Axis {
    match edge {
        Dir::Left | Dir::Right => Axis::Across,
        Dir::Up | Dir::Down => Axis::Down,
    }
}

proptest! {
    #![proptest_config(cases(256))]

    /// A put keeps every page, its id and the order of each path, and the page in focus. The pane
    /// then stands next to the other in a row of the edge's axis, on the edge's side. A put of a
    /// pane beside itself changes nothing.
    #[test]
    fn a_put_stands_the_pane_beside_the_other_and_keeps_all_else(
        (start, _m, first, steps) in run(),
        (i, j, edge) in (any::<prop::sample::Index>(), any::<prop::sample::Index>(), dir()),
    ) {
        for (_, _, t, _) in states(&start, first, &steps) {
            let (x, at) = pick(&t, i, j);
            let put = act(t.clone(), Act::Put { leaf: x, beside: at, edge });
            prop_assert_eq!(put.check(), Ok(()));
            if pane_of(&t, x).contains(&at) {
                prop_assert_eq!(&put, &t);
                continue;
            }
            let (mut was, mut now) = (ids(&t), ids(&put));
            was.sort();
            now.sort();
            prop_assert_eq!(was, now);
            for id in ids(&t) {
                prop_assert_eq!(put.page(id), t.page(id));
                prop_assert_eq!(pane_of(&put, id), pane_of(&t, id));
            }
            prop_assert_eq!(put.focused().id(), t.focused().id());
            let (axis, here, there) = siblings(&put, x, at).expect("the pane stands beside the other");
            let before = matches!(edge, Dir::Left | Dir::Up);
            prop_assert_eq!(axis, axis_of(edge));
            prop_assert_eq!(here + usize::from(before), there + usize::from(!before));
        }
    }
}

/// A pane that is not the focused one of a row of three or more, and one next to it: a page of each,
/// and the edge that puts the pane back on that side of where it stood.
fn neighbour(t: &Desk<Pg>, which: prop::sample::Index) -> Option<(Id, Id, Dir)> {
    let all = panes(t);
    let rows: Vec<_> = all
        .iter()
        .filter(|(_, _, parts)| parts.len() >= 3)
        .collect();
    let (axis, focus, parts) = rows.get(which.index(rows.len().max(1)))?;
    let (after, before) = match axis {
        Axis::Across => (Dir::Right, Dir::Left),
        Axis::Down => (Dir::Down, Dir::Up),
    };
    let page = |k: usize| parts.get(k)?.as_ref().map(|pane| pane[0]);
    (0..parts.len()).filter(|k| k != focus).find_map(|k| {
        let prev = k.checked_sub(1).and_then(page).map(|prev| (prev, after));
        let next = || page(k + 1).map(|next| (next, before));
        let (near, back) = prev.or_else(next)?;
        Some((page(k)?, near, back))
    })
}

/// A put and a put back: a pane that is not a row's focused one, taken from a row of three panes or
/// more and put beside another as a sibling (no row is made), goes back beside the neighbour it
/// left, and the desk is the one it was, ids and every row's focus. The lines at the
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
            |((start, _m, first, steps), k, j, edge): (Run, _, _, _)| {
                let mut any = false;
                for (_, _, t, _) in states(&start, first, &steps) {
                    let Some((x, near, back)) = neighbour(&t, k) else {
                        continue;
                    };
                    let others: Vec<Id> = ids(&t)
                        .into_iter()
                        .filter(|id| !pane_of(&t, x).contains(id))
                        .collect();
                    let Some(&at) = others.get(j.index(others.len().max(1))) else {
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
