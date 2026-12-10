//! The laws behaviours and painters keep, as functions a test calls with its own: the scene's part of the law kit
//! that `clocked::laws` holds for machines. Each panics when its law fails.

use std::fmt::Debug;

use clocked::{Periodic, Runner};

use crate::{Behaviour, Time, pure};

/// Sampling is an applicative homomorphism, at any increasing ticks. `gaps` names the ticks: from tick 0, each gap
/// more. At each of them, a sample of `left` or `right` is what the same behaviour gives at that tick when every tick
/// is sampled, so it depends on its time alone; `left.zip(right).map(join)` samples as `join` of their samples; and
/// `pure` samples as its value.
pub fn sampling_commutes<C, A, B, O, F, G>(
    runner: impl Fn() -> Runner<C>,
    left: impl Fn() -> Behaviour<F>,
    right: impl Fn() -> Behaviour<G>,
    join: impl Fn(A, B) -> O + Copy,
    gaps: &[usize],
) where
    C: Periodic,
    A: Clone + PartialEq + Debug,
    B: Clone + PartialEq + Debug,
    O: PartialEq + Debug,
    F: Fn(Time) -> A,
    G: Fn(Time) -> B,
{
    let (every_left, every_right) = (left(), right());
    let every: Vec<(A, B)> = runner()
        .block(gaps.iter().sum())
        .into_iter()
        .map(|t| (every_left.sample(t), every_right.sample(t)))
        .collect();

    let mut ticks = runner();
    let (some_left, some_right) = (left(), right());
    let both = left().zip(right()).map(move |(l, r)| join(l, r));
    let mut at = 0;
    for &gap in gaps {
        at += gap;
        for t in ticks.block(gap).into_iter().skip(gap.saturating_sub(1)) {
            let (l, r) = every[at - 1].clone();
            let n = t.n();
            assert_eq!(some_left.sample(t), l, "left at tick {n}");
            assert_eq!(some_right.sample(t), r, "right at tick {n}");
            assert_eq!(pure(l.clone()).sample(t), l, "pure at tick {n}");
            assert_eq!(both.sample(t), join(l, r), "zip and map at tick {n}");
        }
    }
}
