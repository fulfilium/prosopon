//! The laws, each as the test with its name.

use clocked::Periodic;
use proptest::prelude::*;
use scene::Time;

use crate::belief::{Belief, Estimate, Met, Seen, WINDOW};
use crate::reading::{Pair, Reading};
use crate::world::{Body, Motor};

const RUNS: u32 = 10_000;

/// A reading of the lean, of the place or of the motor in the first 600 ms, and when it comes.
#[derive(Clone, Copy, Debug)]
struct Late {
    which: usize,
    /// So many milliseconds after it was made.
    by: u32,
}

fn late() -> impl Strategy<Value = Late> {
    let by = prop_oneof![4 => 1..950_u32, 1 => 1100..2000_u32];
    (0..180_usize, by).prop_map(|(which, by)| Late { which, by })
}

/// What the parts said in 600 ms, with the millisecond in which each was said.
fn said() -> Vec<(u32, Seen)> {
    fn at<C: Periodic>(n: u32) -> Time<C> {
        Time::ZERO + f64::from(n) / f64::from(C::RATE)
    }
    let wave = |n: u32| (f64::from(n) / 9.0).sin() / 10.0;
    let leans = (0..120).map(|n| (n * 5, Seen::Lean(Reading::new(at(n), wave(n)))));
    let places = (0..18).map(|n| (n * 100 / 3, Seen::Place(Reading::new(at(n), wave(n)))));
    let motors = (0..42).map(|n| {
        let motor = Motor::Push(50.0 * wave(n));
        (n * 14, Seen::Did(Reading::new(at(n * 14), motor)))
    });
    leans.chain(places).chain(motors).collect()
}

/// The belief after 2.6 s, when the readings come as `comes` says, and how many were refused.
fn heard(comes: &[(u32, Seen)]) -> (Belief, u64) {
    let mut estimate = Estimate::new(Body::default());
    let mut belief = estimate.at(Time::ZERO);
    for ms in 0..=2600_u32 {
        let now = Time::ZERO + f64::from(ms) / 1000.0;
        if ms % 125 == 5 {
            // The other two clocks run a little slow and a little fast.
            let there = f64::from(ms - 3) / 1000.0;
            let (from, to) = (now + -0.005, now);
            estimate.know(Met::Angle(Pair {
                there: Time::ZERO + there * 0.999,
                from,
                to,
            }));
            estimate.know(Met::Picture(Pair {
                there: Time::ZERO + there * 1.001,
                from,
                to,
            }));
        }
        let mut ask = ms % 50 == 0;
        for (_, seen) in comes.iter().filter(|&&(at, _)| at == ms) {
            estimate.hear(now, *seen);
            ask = true;
        }
        if ask {
            belief = estimate.at(now);
        }
    }
    (belief, estimate.refused())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(RUNS))]

    /// 1. In whatever order the same readings come, inside the window, the belief is the same, bit for bit. One that is
    /// older than the window is refused and counted once.
    #[test]
    fn order(late in prop::collection::vec(late(), 0..40)) {
        let said = said();
        let margin = 1000.0 * WINDOW + 50.0;
        let (mut comes, mut in_time) = (said.clone(), said.clone());
        for &Late { which, by } in &late {
            comes[which].0 = said[which].0 + by;
        }
        let refused = |which: usize| f64::from(comes[which].0 - said[which].0) > margin;
        let count = (0..said.len()).map(|which| u64::from(refused(which))).sum::<u64>();
        let mut which = 0;
        in_time.retain(|_| {
            which += 1;
            !refused(which - 1)
        });
        let (belief, refusals) = heard(&comes);
        prop_assert_eq!(belief, heard(&in_time).0);
        prop_assert_eq!(refusals, count);
    }
}
