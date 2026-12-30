//! The laws of the policy a host gives: no bound makes the address reader unbounded, and an address
//! printed under a larger bound reads under a smaller one.

use std::num::NonZeroU8;

use proptest::prelude::*;
use tiles::{Path, parse, print};

use super::check::pages;
use super::laws::{address, cases};
use super::runs::{bare, desk, run, start, states};

/// The head of an address: what stands before a `~` that starts a tree, else all of it.
fn head(s: &str) -> &str {
    match s.rsplit_once('~') {
        Some((h, t)) if t.starts_with(['|', '-', '>']) => h,
        Some(_) | None => s,
    }
}

proptest! {
    /// Under the largest bound a policy can hold, `parse` answers a well-formed desk for any
    /// string, nested rows by the thousand among them.
    #[test]
    fn parse_is_total_under_the_largest_bound((saved, policy) in start(), s in address()) {
        let t = desk(&(saved, policy.with_more(NonZeroU8::MAX)));
        let back = parse(&s, &t);
        prop_assert_eq!(back.check(), Ok(()));
        prop_assert_eq!(print(&parse(&print(&back), &back)), print(&back));
    }
}

proptest! {
    #![proptest_config(cases(256))]

    /// An address printed under a bound reads under a smaller one as a well-formed desk, and one
    /// crowded under the smaller bound reads as its head alone.
    #[test]
    fn an_address_from_a_larger_bound_reads_under_a_smaller(
        (start, _m, first, steps) in run(),
        small in 1u8..8,
    ) {
        let policy = start.1;
        let Some(small) = NonZeroU8::new(small).filter(|s| *s < policy.more()) else {
            return Ok(());
        };
        let lineage = bare(policy.with_more(small));
        let most = 1 + usize::from(small.get());
        for (_, _, t, _) in states(&start, first, &steps) {
            let s = print(&t);
            let back = parse(&s, &lineage);
            prop_assert_eq!(back.check(), Ok(()));
            let paths = t.panes().paths();
            let long = |p: &&Path<_>| p.pages().len() > most;
            if paths.len() > most || paths.iter().any(long) {
                let alone = parse(head(&s), &lineage);
                prop_assert_eq!(pages(&back), pages(&alone), "{}", s);
            }
        }
    }
}
