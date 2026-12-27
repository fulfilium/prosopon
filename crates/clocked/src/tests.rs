//! The pool answers `Full` and `Gone`, the fixed step counts the same however time is split, and a keyed list keeps
//! the laws of a routed product and of its key set, on a clock and machines of the test's own. Machines in columns are the
//! product of the same machines one by one. A list of events with their ticks is the input that has them at those ticks.

use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroUsize;

use proptest::prelude::*;

use crate::laws::{self, Counting, Route, Shape};
use crate::wiring::{Answers, Wire};
use crate::{
    Arrivals, Clock, Delay, DelayLine, Fixed, Full, Gone, Keyed, Lanes, Machine, Part, Periodic,
    Pipe, Pool, Queue, Read, Readout, Reset, Runner, Scalar, Tick, Ticks, Timed, Together, Wiring,
    queue,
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

/// The peak of the input, falling by a quarter each tick.
#[derive(Default)]
struct Level(f32);

fn fall(held: f32, x: f32) -> f32 {
    x.abs().max(held * 0.75)
}

impl Machine for Level {
    type Clock = Beat;
    type In<'t> = f32;
    type Out = f32;
    fn step(&mut self, _: Tick<Beat>, x: f32) -> f32 {
        self.0 = fall(self.0, x);
        self.0
    }

    /// Holds the level in a local for the block.
    fn run<'t>(&mut self, ticks: Ticks<Beat>, input: &[f32], output: &mut [f32])
    where
        Self::In<'t>: Copy,
    {
        let mut held = self.0;
        for (_, &x, out) in ticks.each(input, output) {
            held = fall(held, x);
            *out = held;
        }
        self.0 = held;
    }
}

impl Reset for Level {
    fn reset(&mut self) {
        self.0 = 0.0;
    }
}

impl Readout for Level {
    type Reading = f32;
    fn reading(&self) -> f32 {
        self.0
    }
}

/// A wrong override: it starts each block from rest.
struct Restarts(Level);

impl Machine for Restarts {
    type Clock = Beat;
    type In<'t> = f32;
    type Out = f32;
    fn step(&mut self, tick: Tick<Beat>, x: f32) -> f32 {
        self.0.step(tick, x)
    }

    fn run<'t>(&mut self, ticks: Ticks<Beat>, input: &[f32], output: &mut [f32])
    where
        Self::In<'t>: Copy,
    {
        self.0 = Level::default();
        self.0.run(ticks, input, output);
    }
}

proptest! {
    #[test]
    fn a_level_meter_runs_the_same_however_its_block_is_cut(
        input in prop::collection::vec(-1.0f32..1.0, 64),
        parts in prop::collection::vec(0..=16usize, 0..=4),
    ) {
        laws::blocks_join(Level::default, Level::reading, &input, &parts);
    }
}

#[test]
#[should_panic(expected = "outputs of the parts and of the whole")]
fn a_run_that_restarts_at_each_block_fails_the_cut() {
    laws::blocks_join(|| Restarts(Level::default()), |_| (), &[1.0, 0.0], &[1]);
}

#[test]
fn a_level_meter_keeps_the_laws_of_a_machine() {
    let input = [0.5, -1.0, 0.0, 0.25, 0.0, 0.9, -0.1, 0.0];
    laws::pipe_associates(Level::default, Level::default, Level::default, &input);
    let step = |x, held| {
        let level = fall(held, x);
        (level, level)
    };
    laws::delay_slides(step, |held| held * 0.5, 2.0, &input);
    laws::reset_is_fresh(Level::default, Level::reading, &input[..6], &input[6..]);

    let tape = laws::recorded(Level::default(), Level::reading, &input);
    laws::replay_is_exact(Level::default, Level::reading, &tape);
}

/// A pair that is kicked and then turned and scaled, as one partial of a string does.
struct Turning<X> {
    v: X,
    s: X,
    turn: (X, X),
}

impl<X: Scalar> Machine for Turning<X> {
    type Clock = Beat;
    type In<'t> = f32;
    type Out = X;
    fn step(&mut self, _: Tick<Beat>, kick: f32) -> X {
        let ((cos, sin), s) = (self.turn, self.s - X::from(kick));
        (self.v, self.s) = (self.v * cos - s * sin, self.v * sin + s * cos);
        self.s
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// The array is the product that steps each machine whole. The columns are its machines eight at a time, and their sum
    /// is the array's outputs added down each lane and then across the eight.
    #[test]
    fn columns_are_the_product_of_their_machines(
        parts in prop::collection::vec([-1.0_f32..1.0, -1.0_f32..1.0, -1.0_f32..1.0, -1.0_f32..1.0], 40),
        kicks in prop::collection::vec(-1.0_f32..1.0, 200),
    ) {
        let one_by_one: [Turning<f32>; 40] = std::array::from_fn(|n| {
            let [v, s, cos, sin] = parts[n];
            Turning { v, s, turn: (cos, sin) }
        });
        let mut columns: [Turning<Lanes>; 5] = std::array::from_fn(|group| {
            let field = |of: usize| Lanes(std::array::from_fn(|lane| parts[8 * group + lane][of]));
            Turning { v: field(0), s: field(1), turn: (field(2), field(3)) }
        });
        laws::agree(
            Shape {
                machine: one_by_one,
                input: |kick| [kick; 40],
                output: |out: [f32; 40]| {
                    let down = |lane| (0..5_usize).fold(-0.0, |total, group| total + out[8 * group + lane]);
                    (0..8).fold(-0.0_f32, |total, lane| total + down(lane)).to_bits()
                },
                observe: |parts: &[Turning<f32>; 40]| parts.each_ref().map(|part| [part.v, part.s].map(f32::to_bits)),
            },
            Shape {
                machine: Together(&mut columns),
                input: |kick| kick,
                output: f32::to_bits,
                observe: |columns: &Together<Turning<Lanes>>| std::array::from_fn(|n| {
                    let group = &columns.0[n / 8];
                    [group.v, group.s].map(|field| field.0[n % 8].to_bits())
                }),
            },
            &kicks,
        );
    }
}

#[test]
fn a_step_of_columns_allocates_nothing() {
    let still = || Turning {
        v: Lanes::from(1.0),
        s: Lanes::default(),
        turn: (Lanes::from(0.6), Lanes::from(0.8)),
    };
    let (mut columns, mut runner) = ([still(), still()], Runner::new(Beat));
    let (_, taken) = laws::allocations(|| runner.step(&mut Together(&mut columns), 0.5));
    assert_eq!(taken, 0);
}

/// Writes down each tick and its events, in a number that another order or another tick changes.
struct Heard(u64);

impl Machine for Heard {
    type Clock = Beat;
    type In<'t> = &'t [u8];
    type Out = u64;
    fn step(&mut self, tick: Tick<Beat>, events: &[u8]) -> u64 {
        let write = |total: u64, number: u64| (total ^ number).wrapping_mul(0x0100_0000_01b3);
        let events = events.iter().map(|&event| u64::from(event));
        self.0 = events.fold(write(self.0, 256 + tick.n()), write);
        self.0
    }
}

proptest! {
    /// The blocks are shorter and longer than what one call of `run` is given, and some events lie after the last tick.
    #[test]
    fn a_timed_list_is_the_input_that_has_its_events_at_their_ticks(
        pairs in prop::collection::vec((0..320_u64, any::<u8>()), 0..80),
        blocks in prop::collection::vec(0..150_usize, 0..6),
    ) {
        let len: usize = blocks.iter().sum();
        let events_at = |n: u64| -> Vec<u8> {
            pairs.iter().filter(|&&(tick, _)| tick == n).map(|&(_, event)| event).collect()
        };
        let dense: Vec<_> = (0..len as u64).map(events_at).collect();
        let input: Vec<_> = dense.iter().map(Vec::as_slice).collect();
        let mut wanted = vec![0; len];
        Runner::new(Beat).run(&mut Heard(0), &input, &mut wanted);

        let timed: Timed<u8> = pairs.iter().copied().collect();
        let (mut runner, mut heard, mut got) = (Runner::new(Beat), Heard(0), vec![0; len]);
        let ((), taken) = laws::allocations(|| {
            let mut left = &mut got[..];
            for &block in &blocks {
                let (now, later) = left.split_at_mut(block);
                runner.run_timed(&mut heard, &timed, now);
                left = later;
            }
        });
        prop_assert_eq!(got, wanted);
        prop_assert_eq!(taken, 0);
    }
}

/// [`Heard`] that also takes what waits in a queue, each at the tick that it names.
struct Waiting {
    told: Read<Beat, Queue<(u64, u8), 40>>,
    heard: Heard,
}

impl Waiting {
    fn holding(told: &[(u64, u8)]) -> Self {
        let (mut write, read) = queue();
        for (t, &told) in Runner::new(Beat).block(told.len()).into_iter().zip(told) {
            write.push(t, told).unwrap();
        }
        Self {
            told: read,
            heard: Heard(0),
        }
    }
}

impl Machine for Waiting {
    type Clock = Beat;
    type In<'t> = &'t [u8];
    type Out = u64;
    fn step(&mut self, tick: Tick<Beat>, events: &[u8]) -> u64 {
        while let Some((_, event)) = self.told.pop_if(tick, |&(due, _)| due <= tick.n()) {
            self.heard.step(tick, &[event]);
        }
        self.heard.step(tick, events)
    }
}

/// The place that the device gives with a block, as seen from the end of its last block.
#[derive(Clone, Copy, Debug)]
enum Place {
    /// It left out so many ticks.
    After(u64),
    /// It left out nothing, and gives a place so far back.
    Behind(u64),
}

proptest! {
    /// What the device asks for are places of one stream, which goes on where it does not ask: the events of the ticks
    /// that it left out, in a list or in a queue, are heard at those ticks.
    #[test]
    fn blocks_that_the_device_left_out_change_no_other(
        pairs in prop::collection::vec((0..700_u64, any::<u8>()), 0..80),
        mut told in prop::collection::vec((0..700_u64, any::<u8>()), 0..40),
        blocks in prop::collection::vec(
            (prop_oneof![(1..90_u64).prop_map(Place::After), (0..200_u64).prop_map(Place::Behind)], 0..90_usize),
            0..6,
        ),
        began in 200..10_000_u64,
    ) {
        told.sort_by_key(|&(due, _)| due);
        let timed: Timed<u8> = pairs.into_iter().collect();
        let mut places = Vec::new();
        let mut end = 0;
        // The device's count at each block, and the block's length.
        let mut asked = Vec::new();
        for (place, len) in blocks {
            let (first, at) = match place {
                Place::After(left_out) => (end + left_out, began + end + left_out),
                Place::Behind(back) => (end, began + end - back),
            };
            end = first + len as u64;
            places.extend(first..end);
            asked.push((at, len));
        }
        let mut whole = vec![0; usize::try_from(end).unwrap()];
        Runner::new(Beat).run_timed(&mut Waiting::holding(&told), &timed, &mut whole);
        let wanted: Vec<_> = places.iter().map(|&n| whole[usize::try_from(n).unwrap()]).collect();

        let mut machine = Waiting::holding(&told);
        let (mut runner, mut got) = (Runner::starting(Beat, began), vec![0; places.len()]);
        let ((), taken) = laws::allocations(|| {
            let mut left = &mut got[..];
            for &(at, len) in &asked {
                runner.catch_up(at, &mut machine, |tick| timed.at(tick));
                let (now, later) = left.split_at_mut(len);
                runner.run_timed(&mut machine, &timed, now);
                left = later;
            }
        });
        prop_assert_eq!(got, wanted);
        prop_assert_eq!(taken, 0);
    }
}

/// A part written by hand that says how late it answers.
#[derive(Clone)]
enum Lag {
    Now,
    Later(u64, DelayLine<f32>),
    /// Gives nothing of what it hears.
    Deaf,
}

impl Lag {
    fn new(ticks: u64) -> Self {
        let len = usize::try_from(ticks).expect("a short delay");
        NonZeroUsize::new(len).map_or(Self::Now, |len| {
            Self::Later(ticks, DelayLine::new(len, 0.0))
        })
    }

    /// `ticks` late, or deaf.
    fn or_deaf(ticks: Option<u64>) -> Self {
        ticks.map_or(Self::Deaf, Self::new)
    }
}

impl Machine for Lag {
    type Clock = Beat;
    type In<'t> = f32;
    type Out = f32;
    fn step(&mut self, _: Tick<Beat>, x: f32) -> f32 {
        match self {
            Self::Now => x,
            Self::Later(_, line) => line.feed(|old| (old, x)),
            Self::Deaf => 0.0,
        }
    }

    fn wiring(&self) -> Wiring {
        let delay = match self {
            Self::Now => Delay::After(0),
            Self::Later(ticks, _) => Delay::After(*ticks),
            Self::Deaf => Delay::Never,
        };
        Wiring::part::<Self>(Answers::All(delay))
    }
}

impl Reset for Lag {
    fn reset(&mut self) {
        if let Self::Later(_, line) = self {
            line.reset();
        }
    }
}

/// A [`Lag`] as a part of a keyed list.
struct Held(Lag);

impl Machine for Held {
    type Clock = Beat;
    type In<'t> = (&'t (), f32);
    type Out = f32;
    fn step(&mut self, tick: Tick<Beat>, ((), x): Self::In<'_>) -> f32 {
        self.0.step(tick, x)
    }

    fn wiring(&self) -> Wiring {
        self.0.wiring()
    }
}

impl Reset for Held {
    fn reset(&mut self) {}
}

impl Readout for Held {
    type Reading = ();
    fn reading(&self) {}
}

impl Part for Held {
    type Lent<'t> = &'t ();
    type Ev = f32;
}

fn lags() -> impl Strategy<Value = Option<u64>> {
    prop::option::weighted(0.85, 0..9_u64)
}

/// Inputs no two of which next to each other are alike, and a tick to change one at.
fn signal() -> impl Strategy<Value = (Vec<f32>, usize)> {
    let values = [0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0_f32];
    (0..20_usize).prop_map(move |at| (values.into_iter().cycle().take(at + 30).collect(), at))
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2000))]

    #[test]
    fn the_delay_of_pipes_is_as_described(
        [a, b, c] in [lags(), lags(), lags()],
        (input, at) in signal(),
    ) {
        let make = || {
            Pipe(Pipe(Lag::or_deaf(a), Lag::or_deaf(b)), Lag::or_deaf(c))
        };
        laws::delay_is_as_described(make, &input, at, Wire::Input, 100.0);
    }

    #[test]
    fn the_delay_of_arrays_pools_and_columns_is_as_described(
        [a, b] in [lags(), lags()],
        (input, at) in signal(),
        from in 0..2_usize,
    ) {
        let lag = [Lag::or_deaf(a), Lag::or_deaf(b)];
        let pairs: Vec<[f32; 2]> = input.iter().map(|&x| [x, x]).collect();
        let mut changed = pairs[at];
        changed[from] = 100.0;
        let array = || lag.clone().map(|lag| Pipe(Lag::Now, lag));
        laws::delay_is_as_described(array, &pairs, at, Wire::InputAt(from), changed);

        // The second slot is free, so it gives nothing of what it is told.
        let pool = || {
            let mut slots = lag.clone().into_iter();
            let mut pool = Pool::<Lag, 2>::new(|| slots.next().expect("two slots"));
            pool.spawn().expect("a free slot");
            pool
        };
        laws::delay_is_as_described(pool, &pairs, at, Wire::InputAt(from), changed);

        let columns = || Together(Vec::leak(lag.to_vec()));
        laws::delay_is_as_described(columns, &input, at, Wire::Input, 100.0);
    }
}

#[test]
fn the_delay_of_a_keyed_list_is_as_described() {
    let make = || {
        let mut keyed = Keyed::<u8, Held, (), 2>::new(|| Held(Lag::new(3)), |(), _| Some(&()));
        keyed.reconcile([1, 2]).expect("two slots");
        keyed
    };
    let input = [(&(), (1, 1.0)); 8];
    // Another key is another answer at once, which no part's delay holds back.
    laws::delay_is_as_described(make, &input, 2, Wire::Input, (&(), (2, 1.0)));
}

proptest! {
    /// What is written is in the order of its ticks.
    #[test]
    fn a_queue_before_a_machine_gives_it_what_is_due_at_each_tick(
        mut due in prop::collection::vec(0..40_u8, 0..30),
    ) {
        due.sort_unstable();
        let (mut write, read) = queue::<Beat, Beat, u8, 40>();
        let mut writer = Runner::new(Beat);
        for (t, &value) in writer.block(due.len()).into_iter().zip(&due) {
            write.push(t, value).expect("room for every value");
        }
        let now = |&value: &u8, tick: Tick<Beat>| u64::from(value) <= tick.n();
        let mut arrivals = Arrivals::<Beat, u8, 40, Heard>::new(read, now, Heard(0));

        let (mut got, mut wanted) = (vec![0; 60], vec![0; 60]);
        let ((), taken) = laws::allocations(|| {
            Runner::new(Beat).run(&mut arrivals, &[(); 60], &mut got);
        });
        prop_assert_eq!(taken, 0);

        let (mut heard, mut left) = (Heard(0), &due[..]);
        for (tick, out) in Runner::new(Beat).block(60).into_iter().zip(&mut wanted) {
            let ready = left.iter().take_while(|&&value| now(&value, tick)).count();
            let (first, rest) = left.split_at(ready);
            (*out, left) = (heard.step(tick, first), rest);
        }
        prop_assert_eq!(got, wanted);
    }
}

#[test]
fn the_reading_end_of_a_queue_gives_one_value_a_tick() {
    let (mut write, mut read) = queue::<Beat, Beat, u8, 4>();
    for (t, value) in Runner::new(Beat).block(3).into_iter().zip([7, 8, 9]) {
        write.push(t, value).expect("room for every value");
    }
    let mut got = [None; 5];
    Runner::new(Beat).run(&mut read, &[(); 5], &mut got);
    assert_eq!(got, [Some(7), Some(8), Some(9), None, None]);
}
