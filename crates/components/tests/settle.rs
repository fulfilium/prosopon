//! The laws of `Settle` (§4 of the components plan), over random tick sequences. Run once at
//! `PROPTEST_CASES=20000` before a change to the machine; the committed count is the default.

use clocked::{Events, Runner, laws};
use components::settle::Event;
use components::{Settle, Share};
use proptest::prelude::*;

/// Tells `s` of a frame at each of `at`.
fn frames(s: &mut Settle, at: impl IntoIterator<Item = u64>) {
    let mut events = Runner::new(Events);
    for at in at {
        events.step(s, Event::Frame { at });
    }
}

/// Rounding of one interpolation step.
const EPS: f64 = 1e-9;

fn share() -> impl Strategy<Value = Share> {
    (0u32..=1000).prop_map(|n| Share::clamped(f64::from(n) / 1000.0))
}

/// Instants that only grow, from `start`, and where each one falls.
fn ticks(start: u64) -> impl Strategy<Value = Vec<u64>> {
    proptest::collection::vec(0u64..400, 0..24).prop_map(move |gaps| {
        gaps.into_iter()
            .scan(start, |at, gap| {
                *at += gap;
                Some(*at)
            })
            .collect()
    })
}

fn event() -> impl Strategy<Value = Event> {
    prop_oneof![
        share().prop_map(|to| Event::Rest { to }),
        (share(), 0u64..5_000, 0u32..2_000).prop_map(|(to, at, over)| Event::Set { to, at, over }),
        (0u64..5_000).prop_map(|at| Event::Frame { at }),
    ]
}

fn moving(from: Share, to: Share, at: u64, over: u32) -> Settle {
    let mut s = Settle::resting(from);
    s.set(to, at, over);
    s
}

proptest! {
    /// Rest: from `Resting(s)`, any ticks leave `Resting(s)`, and `shown` is `s`.
    #[test]
    fn a_resting_share_stays(s in share(), at in 0u64..10_000, ticks in ticks(0), probe in 0u64..20_000) {
        let mut m = Settle::resting(s);
        frames(&mut m, ticks);
        prop_assert_eq!(m, Settle::resting(s));
        prop_assert_eq!(m.shown(at.max(probe)), s);
    }

    /// Arrival: whichever ticks were skipped or late, a last tick at or after `at + over` ends at rest on `to`.
    #[test]
    fn a_share_arrives_whatever_ticks_came(
        (from, to) in (share(), share()),
        at in 0u64..10_000,
        over in 1u32..2_000,
        late in 0u64..500,
        early in ticks(0),
    ) {
        let mut m = moving(from, to, at, over);
        let before = early.into_iter().map(|t| at + t % u64::from(over));
        frames(&mut m, before.chain([at + u64::from(over) + late]));
        prop_assert_eq!(m, Settle::resting(to));
    }

    /// Path independence: the reading at `t` after any ticks up to `t` is the reading with no tick.
    #[test]
    fn ticks_change_no_reading(
        (from, to) in (share(), share()),
        at in 0u64..10_000,
        over in 1u32..2_000,
        ticks in ticks(0),
        end in 0u64..3_000,
    ) {
        let untouched = moving(from, to, at, over);
        let mut ticked = untouched;
        let t = at + end;
        frames(&mut ticked, ticks.into_iter().map(|g| at + g).filter(|g| *g <= t));
        prop_assert_eq!(ticked.shown(t), untouched.shown(t));
    }

    /// Bounded and monotone: while moving, `shown` stays between `from` and `to` and only nears `to`.
    #[test]
    fn a_moving_share_stays_between_and_nears(
        (from, to) in (share(), share()),
        at in 0u64..10_000,
        over in 1u32..2_000,
        ticks in ticks(0),
    ) {
        let m = moving(from, to, at, over);
        let (lo, hi) = (from.get().min(to.get()), from.get().max(to.get()));
        let mut last = (from.get() - to.get()).abs();
        for t in ticks {
            let shown = m.shown(at + t).get();
            prop_assert!(shown >= lo - EPS && shown <= hi + EPS, "{shown} outside {lo}..{hi}");
            let left = (shown - to.get()).abs();
            prop_assert!(left <= last + EPS, "moved from {last} to {left} away from the target");
            last = left;
        }
    }

    /// No jump on a retarget: `set` during a move reads, at that instant, what the old move read.
    #[test]
    fn a_retarget_does_not_jump(
        (from, to, next) in (share(), share(), share()),
        at in 0u64..10_000,
        over in 1u32..2_000,
        into in 0u64..2_500,
        over_again in 1u32..2_000,
    ) {
        let mut m = moving(from, to, at, over);
        let a = at + into;
        let before = m.shown(a);
        m.set(next, a, over_again);
        prop_assert_eq!(m.shown(a), before);
    }

    /// Reduced motion: with no time to move, `set` rests on `to` at once.
    #[test]
    fn no_time_means_no_move((from, to) in (share(), share()), at in 0u64..10_000) {
        let mut m = Settle::resting(from);
        m.set(to, at, 0);
        prop_assert_eq!(m, Settle::resting(to));
        prop_assert!(!m.moving());
    }

    #[test]
    fn the_share_is_a_machine(events in proptest::collection::vec(event(), 0..24), cut in 0usize..24) {
        laws::reading_is_pure(Settle::default, 2, &events);
        let tape = laws::recorded(Settle::default(), |s| *s, &events);
        laws::replay_is_exact(Settle::default, |s| *s, &tape);
        laws::blocks_join(Settle::default, |s| *s, &events, &[cut.min(events.len())]);
    }
}
