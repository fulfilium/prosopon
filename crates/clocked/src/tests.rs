//! The pool answers `Full` and `Gone`, the fixed step counts the same however time is split, and `product!` steps,
//! reads and resets every field it names, on a clock and a machine of the test's own.

use std::num::NonZeroUsize;

use crate::laws::{self, Counting, Shape};
use crate::{Clock, Fixed, Full, Gone, Machine, Periodic, Pool, Readout, Reset, Runner, Tick};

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
