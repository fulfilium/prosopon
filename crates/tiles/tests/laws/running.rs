//! Which running pages a drawing keeps: each page once, those drawn first, those held out of sight
//! bounded and the latest, a page never mounted let go.

use proptest::prelude::*;
use tiles::{Fate, Running, Wanted, kept};

/// Pages of one text have the same number of tens.
fn text(page: u8) -> u8 {
    page / 10
}

fn mounted(page: u8, seen: u64) -> Running<u8> {
    Running::Mounted {
        page,
        text: text(page),
        seen,
    }
}

fn want(page: u8) -> Wanted<u8> {
    Wanted {
        page,
        text: text(page),
    }
}

/// The pages running, those drawn, those open out of sight, and how many of those a host keeps.
type Drawing = (Vec<Running<u8>>, Vec<Wanted<u8>>, Vec<Wanted<u8>>, usize);

fn drawing() -> impl Strategy<Value = Drawing> {
    let running =
        prop::collection::btree_map(0..60u8, prop::option::weighted(0.9, 0..1000u64), 0..12)
            .prop_map(|pages| {
                let each = pages.into_iter();
                each.map(|(page, seen)| seen.map_or(Running::Waiting, |seen| mounted(page, seen)))
                    .collect()
            });
    let open = prop::collection::btree_set(0..60u8, 1..20).prop_flat_map(|pages| {
        Just(pages.into_iter().map(want).collect::<Vec<_>>()).prop_shuffle()
    });
    (running, open, 1..4usize, 0..12usize).prop_map(|(running, mut drawn, sight, keep)| {
        let out = drawn.split_off(sight.min(drawn.len()));
        (running, drawn, out, keep)
    })
}

fn page(r: &Running<u8>) -> Option<(u8, u64)> {
    match r {
        Running::Waiting => None,
        Running::Mounted { page, seen, .. } => Some((*page, *seen)),
    }
}

proptest! {
    #[test]
    fn each_page_is_drawn_hidden_or_let_go_once((running, drawn, out, keep) in drawing()) {
        let fates = kept(&running, &drawn, &out, keep);
        prop_assert_eq!(fates.len(), running.len());
        let stay: Vec<Fate> = fates.iter().copied().filter(|f| *f != Fate::Gone).collect();
        for (i, fate) in stay.iter().enumerate() {
            prop_assert!(!stay[i + 1..].contains(fate), "an open page keeps one running page");
        }
        prop_assert!(fates.iter().filter(|f| matches!(f, Fate::Hidden(_))).count() <= keep);
        for (r, f) in running.iter().zip(&fates) {
            match (*f, page(r)) {
                (Fate::Gone, _) => {}
                (_, None) => prop_assert!(false, "a page never mounted is kept"),
                (Fate::Drawn(j), Some((p, _))) => prop_assert_eq!(drawn[j].text, text(p)),
                (Fate::Hidden(j), Some((p, _))) => prop_assert_eq!(out[j].text, text(p)),
            }
        }
        // A page in sight that runs goes on.
        for (j, w) in drawn.iter().enumerate() {
            if let Some(i) = running.iter().position(|r| page(r).is_some_and(|(p, _)| p == w.page)) {
                prop_assert_eq!(fates[i], Fate::Drawn(j));
            }
        }
        // One let go that a page out of sight would hold was drawn no later than each hidden.
        let hidden = running.iter().zip(&fates).filter(|(_, f)| matches!(f, Fate::Hidden(_)));
        let hidden: Vec<u64> = hidden.filter_map(|(r, _)| page(r).map(|(_, seen)| seen)).collect();
        if hidden.len() == keep {
            let least = hidden.iter().copied().min().unwrap_or(u64::MAX);
            for (r, f) in running.iter().zip(&fates) {
                if let (Fate::Gone, Some((p, seen))) = (*f, page(r))
                    && out.iter().any(|w| w.page == p)
                {
                    prop_assert!(seen <= least, "{seen} let go before {least}");
                }
            }
        }
    }
}

#[test]
fn another_day_of_one_text_goes_on_in_the_page_that_runs() {
    let fates = kept(&[mounted(11, 1)], &[want(12)], &[], 10);
    assert_eq!(fates, [Fate::Drawn(0)]);
}

#[test]
fn a_day_that_was_taken_out_is_its_own_page() {
    // The text goes on with the day that is open in its window, and the other is made.
    let fates = kept(&[mounted(11, 1)], &[want(12), want(11)], &[], 10);
    assert_eq!(fates, [Fate::Drawn(1)]);
    let fates = kept(&[mounted(11, 1)], &[want(12)], &[want(11)], 10);
    assert_eq!(fates, [Fate::Hidden(0)]);
}

#[test]
fn a_page_never_mounted_is_let_go_so_it_is_made_again() {
    let waiting = [Running::Waiting];
    assert_eq!(kept(&waiting, &[], &[want(1)], 10), [Fate::Gone]);
    assert_eq!(kept(&waiting, &[want(1)], &[], 10), [Fate::Gone]);
}
