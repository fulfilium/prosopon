//! The laws of a layout kept as plain data: what `load` reads back of what `save` wrote, and what
//! it refuses.

use proptest::prelude::*;
use std::num::NonZeroU8;
use tiles::{Axis, Page, Pane, Panes, Pin, Place, Saved, Tabs, Tiles, Tree, Unfit, load, save};

use super::laws::cases;
use super::page::{Kind, Pg, pg};
use super::runs::{home, run, states, tabs};

fn free(t: &Tiles<Pg>) -> usize {
    t.root()
        .iter()
        .map(|w| {
            let leaves = w.leaves();
            leaves
                .iter()
                .filter(|l| l.page().pin() == Pin::Free)
                .count()
        })
        .max()
        .unwrap_or(0)
}

proptest! {
    #![proptest_config(cases(256))]

    /// `load` of what `save` wrote is the same pages, axes, lines and focus, and what is remembered
    /// of the lines a person moved, into a fresh lineage and into the tiles it was saved from; ids
    /// are a running page's, so they are fresh.
    #[test]
    fn a_saved_layout_loads_as_the_same_tree((home, policy) in home(), run in run()) {
        let (_, _, first, steps) = run;
        let fresh = Tiles::new(home.clone(), policy).expect("the generated home is well formed");
        for (_, _, t, _) in states((home, policy), first, &steps) {
            let saved = save(&t);
            let back = load(&saved, &fresh);
            prop_assert_eq!(back.as_ref().map(save), Ok(saved.clone()));
            let again = load(&saved, &t);
            prop_assert_eq!(again.as_ref().map(save), Ok(saved));
            prop_assert_eq!(again.map(|a| a.check()), Ok(Ok(())));
        }
    }

    /// Under a smaller bound, a saved layout is refused as crowded where a workspace holds more
    /// free leaves than the bound, and loads as it was saved where none does.
    #[test]
    fn a_layout_crowded_under_the_receivers_bound_is_refused(
        (home, policy) in home(),
        run in run(),
        small in 1u8..8,
    ) {
        let (_, _, first, steps) = run;
        let Some(small) = NonZeroU8::new(small) else { return Ok(()) };
        let Ok(lineage) = Tiles::new(home.clone(), policy.with_most(small)) else {
            return Ok(());
        };
        for (_, _, t, _) in states((home, policy), first, &steps) {
            let loaded = load(&save(&t), &lineage);
            if free(&t) > usize::from(small.get()) {
                prop_assert_eq!(loaded.map(|_| ()), Err(Unfit::Crowded));
            } else {
                prop_assert_eq!(loaded.map(|l| save(&l)), Ok(save(&t)));
            }
        }
    }
}

/// A row of leaves, a line before each but the first.
fn row(first: Pg, rest: Vec<(u16, Pg)>) -> Tree<Pg> {
    let mut rest = rest
        .into_iter()
        .map(|(at, p)| (Place::at(at).expect("inside the whole"), Pane::Leaf(p)));
    let second = rest.next().expect("a second pane");
    let panes = Panes::new(Pane::Leaf(first), second, rest.collect(), 0);
    Tree::Row(Axis::Across, panes)
}

/// Each way a tree is not well formed is refused with its own reason.
#[test]
fn a_layout_that_is_not_well_formed_is_refused_with_the_reason() {
    let list = |n| pg(Kind::List, n);
    let side = |n| pg(Kind::Side, n);
    let home = Tabs::of(Tree::Leaf(list(0)));
    let lineage = Tiles::new(home, tiles::Policy::default()).expect("a list is a home");
    let lists = (1..5).map(|n| (1000 * u16::from(n), list(n))).collect();
    let cases = [
        (vec![Tree::Leaf(list(1))], Ok(())),
        (vec![row(list(0), vec![(0, list(1))])], Ok(())),
        (
            vec![row(list(0), vec![(2000, list(1)), (1000, list(2))])],
            Err(Unfit::Lines),
        ),
        (vec![row(side(0), vec![(2000, list(1))])], Err(Unfit::Pin)),
        (vec![row(side(0), vec![(2000, side(1))])], Err(Unfit::Pin)),
        (vec![row(list(0), lists)], Err(Unfit::Crowded)),
        (
            vec![Tree::Leaf(list(0)), Tree::Leaf(list(1))],
            Err(Unfit::Root),
        ),
    ];
    for (all, want) in cases {
        let saved = Saved {
            root: tabs(all, |_| 0),
            habits: Vec::new(),
        };
        let got = load(&saved, &lineage).map(|t| save(&t));
        assert_eq!(got, want.map(|()| saved), "{want:?}");
    }
}
