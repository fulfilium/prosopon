//! The claims the note's chain numbers rest on: each composite computes what the hand-written loop computes, bit for
//! bit; the chain's parts keep `clocked::laws`; stepping and reset allocate nothing; and a store lent to parts as
//! `&'t S` keeps interchange however the parts are ordered.

use clocked::laws::{self, Counting, allocations};
use clocked::{Machine, Pipe, Prev, Readout, Reset, Runner, Tick};
use clocked_derive::Part;
use machines_measure::Audio;
use machines_measure::chain::{Chain, Echo, Gain, Hand, Smooth, line, run_wired, tone, wired};
use machines_measure::combinators::Arrow;

#[global_allocator]
static COUNTING: Counting = Counting;

fn same(a: &[f32], b: &[f32]) -> bool {
    a.iter().zip(b).all(|(x, y)| x.to_bits() == y.to_bits())
}

#[test]
fn each_composite_is_the_loop_by_hand() {
    let input = tone(20_000);
    let [mut plain, mut arrows, mut fields, mut locals] = [(); 4].map(|()| vec![0.0; input.len()]);
    Runner::new(Audio).run(&mut Chain::new(), &input, &mut plain);
    let machine = wired();
    run_wired(&machine, &mut machine.start(), &input, &mut arrows);
    Hand::start().run(&input, &mut fields);
    Hand::start().run_in_registers(&input, &mut locals);
    assert!(same(&plain, &arrows) && same(&plain, &fields) && same(&plain, &locals));
}

#[test]
fn ten_thousand_steps_allocate_nothing() {
    let input = tone(10_000);
    let mut output = vec![0.0; input.len()];
    let mut chain = Box::new(Chain::new());
    let mut audio = Runner::new(Audio);
    let ((), taken) = allocations(|| audio.run(&mut *chain, &input, &mut output));
    assert_eq!(taken, 0);
}

#[test]
fn the_chain_keeps_the_laws() {
    let smooth = || Smooth { y: Prev::new(0.0) };
    let echo = || Echo { line: line() };
    let tone = tone(30_000);
    laws::pipe_associates(|| Gain, smooth, echo, &tone);
    let smoothing = |x: f32, y: f32| {
        let y = y + 0.01 * (x - y);
        (y, y)
    };
    laws::delay_slides(smoothing, |y| 0.5 * y, 0.25, &tone);
    let (before, after) = tone.split_at(20_000);
    laws::reset_is_fresh(Chain::new, |_| (), before, after);
}

/// The store an owner lends its parts for one tick: a column of counts, one an entity.
type Counts = [u32; 4];

/// A change a part answers; the owner folds the tick's changes once, after every part has stepped.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Add {
    to: usize,
    by: u32,
}

/// A part that reads the version of the store its tick began with, borrowed for the tick, keeps a total of what it
/// read, and asks for a change to another entity.
struct Tally {
    at: usize,
    seen: u32,
}

impl Machine for Tally {
    type Clock = Audio;
    type In<'t> = (&'t Counts, u32);
    type Out = Add;
    fn step(&mut self, _: Tick<Audio>, (counts, x): (&Counts, u32)) -> Add {
        self.seen = self.seen.wrapping_mul(31).wrapping_add(counts[self.at] ^ x);
        Add {
            to: (self.at + 1) % 4,
            by: self.seen % 7,
        }
    }
}

impl Reset for Tally {
    fn reset(&mut self) {
        self.seen = 0;
    }
}

impl Readout for Tally {
    type Reading = u32;
    fn reading(&self) -> u32 {
        self.seen
    }
}

/// A part after a tally, with state of its own: it doubles every third change it is handed.
struct Every {
    handed: u32,
}

impl Machine for Every {
    type Clock = Audio;
    type In<'t> = Add;
    type Out = Add;
    fn step(&mut self, _: Tick<Audio>, add: Add) -> Add {
        self.handed += 1;
        Add {
            by: add.by << u32::from(self.handed.is_multiple_of(3)),
            ..add
        }
    }
}

impl Reset for Every {
    fn reset(&mut self) {
        self.handed = 0;
    }
}

impl Readout for Every {
    type Reading = u32;
    fn reading(&self) -> u32 {
        self.handed
    }
}

/// Two parts stepped in the order written, first then second.
#[derive(Part)]
#[part(clock = Audio, every_tick)]
struct Both<
    A: Machine<Clock = Audio> + Readout + Reset,
    B: Machine<Clock = Audio> + Readout + Reset,
> {
    first: A,
    second: B,
}

/// The product with its second part stepped first, to show the order of stepping does not reach the store.
struct Backwards<A, B> {
    first: A,
    second: B,
}

impl<A: Machine<Clock = Audio>, B: Machine<Clock = Audio>> Machine for Backwards<A, B> {
    type Clock = Audio;
    type In<'t> = BothFields<A::In<'t>, B::In<'t>>;
    type Out = BothFields<A::Out, B::Out>;
    fn step(&mut self, t: Tick<Audio>, input: Self::In<'_>) -> Self::Out {
        let second = self.second.step(t, input.second);
        BothFields {
            first: self.first.step(t, input.first),
            second,
        }
    }
}

/// The owner of the store: each tick it lends the parts one version, then folds their changes in the product's
/// order.
struct Owner<M> {
    counts: Counts,
    parts: M,
}

impl<M> Owner<M>
where
    M: for<'t> Machine<
            Clock = Audio,
            In<'t> = BothFields<(&'t Counts, u32), (&'t Counts, u32)>,
            Out = BothFields<Add, Add>,
        >,
{
    fn step(&mut self, runner: &mut Runner<Audio>, (x, y): (u32, u32)) -> Counts {
        let BothFields { first, second } = runner.step(
            &mut self.parts,
            BothFields {
                first: (&self.counts, x),
                second: (&self.counts, y),
            },
        );
        for Add { to, by } in [first, second] {
            self.counts[to] = self.counts[to].wrapping_add(by);
        }
        self.counts
    }
}

#[test]
fn a_lent_store_keeps_interchange_and_ignores_the_order_of_stepping() {
    let tally = |at| Tally { at, seen: 0 };
    let every = || Every { handed: 0 };
    let mut piped_products = Owner {
        counts: [0; 4],
        parts: Pipe(
            Both {
                first: tally(0),
                second: tally(2),
            },
            Both {
                first: every(),
                second: every(),
            },
        ),
    };
    let mut product_of_pipes = Owner {
        counts: [0; 4],
        parts: Both {
            first: Pipe(tally(0), every()),
            second: Pipe(tally(2), every()),
        },
    };
    let mut backwards = Owner {
        counts: [0; 4],
        parts: Backwards {
            first: Pipe(tally(0), every()),
            second: Pipe(tally(2), every()),
        },
    };
    let mut runners = [(); 3].map(|()| Runner::new(Audio));
    for n in 0..10_000u32 {
        let x = (n.wrapping_mul(2_654_435_761), n % 13);
        let counts = piped_products.step(&mut runners[0], x);
        assert_eq!(counts, product_of_pipes.step(&mut runners[1], x));
        assert_eq!(counts, backwards.step(&mut runners[2], x));
    }
}
