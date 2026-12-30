//! The laws of a desk kept as plain data: what `load` reads back of what `save` wrote, and what it
//! refuses.

use std::num::NonZeroU8;

use proptest::prelude::*;
use tiles::{Axis, Desk, Pane, Panes, Path, Place, Policy, Saved, Tree, Unfit, load, save};

use super::laws::cases;
use super::page::{Kind, Pg, pg};
use super::runs::{bare, run, states};

/// The most of its panes, and of the pages of any path of it, kept ones among them.
fn most(t: &Desk<Pg>) -> usize {
    let on = t.panes().paths();
    let pages = on.iter().copied().chain(t.left()).map(|p| p.pages().len());
    pages.chain([on.len()]).max().unwrap_or(0)
}

proptest! {
    #![proptest_config(cases(256))]

    /// `load` of what `save` wrote is the same pages, axes, lines and focus, the same applications
    /// kept where you were in them, and what is remembered of the lines a person moved, into a new
    /// desk and into the one it was saved from; ids are a running page's, so they are fresh. Under a
    /// smaller bound it is refused as crowded where it holds more than that, and else the same.
    #[test]
    fn a_saved_desk_loads_as_the_same_desk((start, _m, first, steps) in run(), small in 1u8..8) {
        let small = NonZeroU8::new(small).expect("one to seven");
        for (_, _, t, _) in states(&start, first, &steps) {
            let saved = save(&t);
            let back = load(&saved, &bare(start.1));
            prop_assert_eq!(back.as_ref().map(save), Ok(saved.clone()));
            let text = serde_json::to_string(&saved).expect("plain data");
            prop_assert_eq!(serde_json::from_str::<Saved<Pg>>(&text).ok(), Some(saved.clone()), "{}", text);
            let again = load(&saved, &t);
            prop_assert_eq!(again.as_ref().map(save), Ok(saved.clone()));
            prop_assert_eq!(again.map(|a| a.check()), Ok(Ok(())));
            let less = load(&saved, &bare(start.1.with_more(small)));
            let crowded = most(&t) > 1 + usize::from(small.get());
            prop_assert_eq!(less.map(|l| save(&l)), if crowded { Err(Unfit::Crowded) } else { Ok(saved) });
        }
    }
}

/// `parts` in a row, a line before each but the first, which has none.
fn row<T>(first: T, rest: Vec<(u16, T)>) -> Panes<T> {
    let mut rest = rest
        .into_iter()
        .map(|(at, p)| (Place::at(at).expect("inside the whole"), p));
    let second = rest.next().expect("a second part");
    Panes::new(first, second, rest.collect(), 0)
}

fn panes(first: Pg, rest: Vec<(u16, Pg)>) -> Tree<Pg> {
    let one = |p| Pane::Path(Path::One(p));
    let rest = rest.into_iter().map(|(at, p)| (at, one(p))).collect();
    Tree::Row(Axis::Across, row(one(first), rest))
}

/// Each way a desk is not well formed is refused with its own reason.
#[test]
fn a_desk_that_is_not_well_formed_is_refused_with_the_reason() {
    let list = |n| pg(Kind::List, n);
    let column = |n| pg(Kind::Column, n);
    let lists = || (1..5).map(|n| (1000 * u16::from(n), list(n))).collect();
    let path = |rest| Path::Row(row(list(0), rest));
    let one = || Tree::Path(Path::One(list(1)));
    let cases = [
        (one(), vec![path(vec![(0, column(1))])], Ok(())),
        (panes(list(0), vec![(0, list(1))]), vec![], Ok(())),
        (
            panes(list(0), vec![(2000, list(1)), (1000, list(2))]),
            vec![],
            Err(Unfit::Lines),
        ),
        (
            one(),
            vec![path(vec![(2000, column(1)), (1000, column(2))])],
            Err(Unfit::Lines),
        ),
        (panes(list(0), lists()), vec![], Err(Unfit::Crowded)),
        (Tree::Path(path(lists())), vec![], Err(Unfit::Crowded)),
        (
            Tree::Path(path(vec![(1000, list(0))])),
            vec![],
            Err(Unfit::Again),
        ),
        // A column belongs to the first list, so each of the two is a path of that application.
        (
            panes(list(0), vec![(1000, column(1))]),
            vec![],
            Err(Unfit::Twice),
        ),
        (one(), vec![Path::One(list(1))], Err(Unfit::Twice)),
    ];
    for (panes, left, want) in cases {
        let saved = Saved {
            panes,
            left,
            habits: Vec::new(),
        };
        let got = load(&saved, &bare(Policy::default())).map(|t| save(&t));
        assert_eq!(got, want.map(|()| saved), "{want:?}");
    }
}
