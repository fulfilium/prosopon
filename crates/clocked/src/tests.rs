//! The pool answers `Full` and `Gone`, the fixed step counts the same however time is split, `product!` steps, reads
//! and resets every field it names, and a keyed list keeps the laws of a routed product and of its key set, on a clock
//! and machines of the test's own.

use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroUsize;

use proptest::prelude::*;

use crate::laws::{self, Counting, Route, Shape};
use crate::{
    Clock, Fixed, Full, Gone, Keyed, Machine, Part, Periodic, Pool, Readout, Reset, Runner, Tick,
};

#[global_allocator]
static COUNTING: Counting = Counting;

struct Beat;
impl Clock for Beat {}
impl Periodic for Beat {
    const RATE: u32 = 48_000;
}

/// A machine whose state is the number of ticks it has seen.
struct Count(u32);

impl Machine for Count {
    type Clock = Beat;
    type In<'t> = ();
    type Out = u32;
    fn step(&mut self, _: Tick<Beat>, (): ()) -> u32 {
        self.0 += 1;
        self.0
    }
}

impl Reset for Count {
    fn reset(&mut self) {
        self.0 = 0;
    }
}

impl Readout for Count {
    type Reading = u32;
    fn reading(&self) -> u32 {
        self.0
    }
}

#[test]
fn the_pool_answers_full_and_gone_and_allocates_nothing() {
    let mut bank = Pool::<Count, 2>::new(|| Count(0));
    let ((), taken) = laws::allocations(|| {
        let first = bank.spawn().expect("a free slot");
        bank.spawn().expect("a second free slot");
        assert_eq!(bank.spawn(), Err(Full(())));
        assert_eq!(bank.free(first), Ok(()));
        assert!(bank.get(first).is_err());
        let again = bank.spawn().expect("the freed slot");
        assert_ne!(
            again, first,
            "a freed id stays gone when its slot is spawned again"
        );
        assert_eq!(bank.free(first), Err(Gone));
        bank.reset();
        assert_eq!(bank.free(again), Err(Gone), "a reset frees every slot");
    });
    assert_eq!(taken, 0);
}

#[test]
fn the_fixed_step_counts_the_same_however_time_is_split() {
    let make = || Fixed::new(Runner::new(Beat), NonZeroUsize::new(4_800).expect("not 0"));
    let frames: Vec<u64> = (0..600u64)
        .map(|n| 16_666_667 + n * 7_919 % 2_000_000)
        .collect();
    laws::fixed_step_ignores_the_split(make, &frames);
    let total: u64 = frames.iter().sum();
    laws::fixed_step_ignores_the_split(make, &[total]);
    laws::fixed_step_ignores_the_split(make, &vec![1; 100_000]);
    laws::fixed_step_ignores_the_split(make, &[total / 3, 1, total / 3, 250_000_000]);
}

crate::product! {
    struct Pair, PairIn, PairOut, PairReading on Beat { left: Count, right: Count }
}

#[test]
fn a_product_steps_and_resets_each_field() {
    let make = || Pair {
        left: Count(0),
        right: Count(10),
    };
    let mut runner = Runner::new(Beat);
    let mut pair = make();
    let mut step = |pair: &mut Pair| {
        let out = runner.step(
            pair,
            PairIn {
                left: (),
                right: (),
            },
        );
        (out.left, out.right)
    };
    assert_eq!(step(&mut pair), (1, 11));
    assert_eq!(step(&mut pair), (2, 12));
    pair.reset();
    assert_eq!(step(&mut pair), (1, 1), "a reset reaches every field");
}

/// `product!`, the pair and the array of two are one product, read as the record, pair or array of the fields'
/// readings.
#[test]
fn a_product_reads_each_field() {
    let pair = || (Count(0), Count(10));
    laws::agree(
        Shape {
            machine: Pair {
                left: Count(0),
                right: Count(10),
            },
            input: |()| PairIn {
                left: (),
                right: (),
            },
            output: |out: PairOut| (out.left, out.right),
            observe: |m: &Pair| {
                let PairReading { left, right } = m.reading();
                (left, right)
            },
        },
        Shape {
            machine: pair(),
            input: |()| ((), ()),
            output: |out| out,
            observe: Readout::reading,
        },
        &[(); 5],
    );
    laws::agree(
        Shape {
            machine: [Count(0), Count(10)],
            input: |()| [(); 2],
            output: |[l, r]: [u32; 2]| (l, r),
            observe: |m: &[Count; 2]| {
                let [l, r] = m.reading();
                (l, r)
            },
        },
        Shape {
            machine: pair(),
            input: |()| ((), ()),
            output: |out| out,
            observe: Readout::reading,
        },
        &[(); 5],
    );
}

/// What a tally is told: add its step, or clear.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Tap {
    Add,
    Clear,
}

/// A part whose state is a total, lent the step it adds.
struct Tally(u32);

impl Machine for Tally {
    type Clock = Beat;
    type In<'t> = (&'t u32, Tap);
    type Out = u32;
    fn step(&mut self, _: Tick<Beat>, (step, tap): Self::In<'_>) -> u32 {
        self.0 = match tap {
            Tap::Add => self.0 + step,
            Tap::Clear => 0,
        };
        self.0
    }
}

impl Readout for Tally {
    type Reading = u32;
    fn reading(&self) -> u32 {
        self.0
    }
}

impl Reset for Tally {
    fn reset(&mut self) {
        self.0 = 0;
    }
}

impl Part for Tally {
    type Lent<'t> = &'t u32;
    type Ev = Tap;
}

/// Each key's step, for keys 0 to 4; key 5 has no entry.
type Steps = BTreeMap<u8, u32>;

fn steps() -> Steps {
    (0..5).map(|key| (key, u32::from(key) + 1)).collect()
}

type Tallies = Keyed<u8, Tally, Steps, 4>;

fn tallies() -> Tallies {
    Keyed::new(|| Tally(0), |steps, key| steps.get(key))
}

/// A list that has followed `keys` and stepped `events`.
fn tallies_after(keys: &[u8], events: &[(u8, Tap)]) -> Tallies {
    let store = steps();
    let mut list = tallies();
    list.reconcile(keys.iter().copied()).ok();
    let mut runner = Runner::new(Beat);
    for &event in events {
        runner.step(&mut list, (&store, event)).ok();
    }
    list
}

fn tap() -> impl Strategy<Value = Tap> {
    prop_oneof![4 => Just(Tap::Add), 1 => Just(Tap::Clear)]
}

fn events() -> impl Strategy<Value = Vec<(u8, Tap)>> {
    prop::collection::vec((0u8..6, tap()), 0..24)
}

fn keys() -> impl Strategy<Value = Vec<u8>> {
    prop::collection::vec(0u8..6, 0..8)
}

proptest! {
    #[test]
    fn a_key_steps_alone(held in prop::collection::btree_set(0u8..5, 1..=4), at in any::<prop::sample::Index>(),
                         before in events(), events in events()) {
        let held: Vec<u8> = held.into_iter().collect();
        let key = held[at.index(held.len())];
        let store = steps();
        let list = tallies_after(&held, &before);
        let child = Tally(list.reading()[&key]);
        laws::locality(
            list,
            child,
            &store,
            &store[&key],
            &Route {
                event: |(k, tap)| (k == key).then_some(tap),
                output: |out: Result<(u8, u32), Gone>| out.ok().and_then(|(k, out)| (k == key).then_some(out)),
                reading: |mut reading: BTreeMap<u8, u32>| reading.remove(&key),
            },
            &events,
        );
    }

    #[test]
    fn events_for_two_keys_commute(held in keys(), before in events(), a in (0u8..6, tap()), b in (0u8..6, tap())) {
        prop_assume!(a.0 != b.0);
        laws::events_commute(|| tallies_after(&held, &[]), &steps(), &before, &a, &b);
    }

    #[test]
    fn reconcile_is_idempotent(held in keys(), before in events(), keys in keys(), probe in events()) {
        laws::reconcile_is_idempotent(|| tallies_after(&held, &before), &steps(), &keys, &probe);
    }

    #[test]
    fn reconcile_ignores_order(held in keys(), before in events(), keys in keys(), probe in events()) {
        let mut reordered = keys.clone();
        reordered.reverse();
        reordered.extend(keys.iter().take(2));
        laws::reconcile_ignores_order(|| tallies_after(&held, &before), &steps(), &keys, &reordered, &probe);
    }

    #[test]
    fn reconcile_commutes_with_a_step(held in keys(), before in events(), keys in keys(), tap in tap(),
                                      at in any::<prop::sample::Index>(), probe in events()) {
        let before_keys = tallies_after(&held, &before).reading();
        let kept: Vec<u8> = keys.iter().copied().filter(|key| before_keys.contains_key(key)).collect();
        prop_assume!(!kept.is_empty());
        let event = (kept[at.index(kept.len())], tap);
        laws::reconcile_commutes_with_step(|| tallies_after(&held, &before), &steps(), &keys, &event, &probe);
    }

    #[test]
    fn a_new_key_is_fresh(held in prop::collection::btree_set(0u8..5, 0..=3), new in 0u8..5, before in events(),
                          events in events()) {
        prop_assume!(!held.contains(&new));
        let held: Vec<u8> = held.into_iter().collect();
        let mut keys = held.clone();
        keys.push(new);
        laws::new_key_is_fresh(|| tallies_after(&held, &before), || Tally(0), &steps(), &keys, &new, &events);
    }
}

#[test]
fn a_keyed_list_reads_purely_and_resets_fresh() {
    let store = steps();
    let input: Vec<(&Steps, (u8, Tap))> = (0..20u8)
        .map(|n| {
            (
                &store,
                (n % 6, if n % 7 == 6 { Tap::Clear } else { Tap::Add }),
            )
        })
        .collect();
    laws::reading_is_pure(|| tallies_after(&[0, 2, 5], &[]), 3, &input);
    let mut used = tallies_after(&[0, 2, 5], &[(0, Tap::Add), (2, Tap::Add)]);
    let ((), taken) = laws::allocations(|| used.reset());
    assert_eq!(taken, 0, "reset allocates");
    let shape = |list| Shape {
        machine: list,
        input: |(store, event)| (store, event),
        output: |out| out,
        observe: Readout::reading,
    };
    laws::agree(shape(used), shape(tallies()), &input);
}

#[test]
fn a_full_list_names_the_first_key_without_a_part() {
    let mut list = tallies();
    assert_eq!(list.reconcile([4, 0, 2, 1, 3, 3]), Err(Full(4)));
    assert_eq!(
        list.reading().into_keys().collect::<BTreeSet<_>>(),
        BTreeSet::from([0, 1, 2, 3])
    );
    assert_eq!(list.reconcile([4, 1]), Ok(()));
    assert_eq!(list.reading(), BTreeMap::from([(1, 0), (4, 0)]));
}
