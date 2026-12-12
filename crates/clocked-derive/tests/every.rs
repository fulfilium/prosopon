//! A struct on every tick steps, reads and resets every field it names, on a periodic clock as much as on an event
//! clock: a record of the fields' inputs is stepped once a tick, as a pair of machines was. It agrees with the array
//! of its fields where they are one type, nests associatively, has the struct of one field as its unit, and
//! interchanges with pipe.

use clocked::laws::{self, Shape};
use clocked::{Clock, Machine, Periodic, Pipe, Readout, Reset, Runner, Tick};
use clocked_derive::Part;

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

/// A machine whose state is the sum of what it has been given.
#[derive(Clone, Copy)]
struct Total(u32);

impl Machine for Total {
    type Clock = Beat;
    type In<'t> = u32;
    type Out = u32;
    fn step(&mut self, _: Tick<Beat>, x: u32) -> u32 {
        self.0 += x;
        self.0
    }
}

impl Reset for Total {
    fn reset(&mut self) {
        self.0 = 0;
    }
}

impl Readout for Total {
    type Reading = u32;
    fn reading(&self) -> u32 {
        self.0
    }
}

#[derive(Part)]
#[part(clock = Beat, every_tick, derive(Debug, PartialEq))]
struct Pair {
    left: Count,
    right: Count,
}

#[test]
fn a_product_steps_and_resets_each_field() {
    let mut runner = Runner::new(Beat);
    let mut pair = Pair {
        left: Count(0),
        right: Count(10),
    };
    let mut step = |pair: &mut Pair| {
        let out = runner.step(
            pair,
            PairFields {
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

/// The record and the array of two are one product, read as the record or array of the fields' readings.
#[test]
fn a_product_reads_each_field() {
    laws::agree(
        Shape {
            machine: Pair {
                left: Count(0),
                right: Count(10),
            },
            input: |()| PairFields {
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
            machine: [Count(0), Count(10)],
            input: |()| [(); 2],
            output: |[l, r]: [u32; 2]| (l, r),
            observe: |m: &[Count; 2]| {
                let [l, r] = m.reading();
                (l, r)
            },
        },
        &[(); 5],
    );
}

/// Two machines of any clock, as a record of two.
#[derive(Part)]
#[part(clock = <A as Machine>::Clock, every_tick, derive(Clone, Copy, Debug, PartialEq))]
struct Both<A: Readout + Reset, B: Readout + Reset + Machine<Clock = A::Clock>> {
    first: A,
    second: B,
}

/// A record of one machine.
#[derive(Part)]
#[part(clock = Beat, every_tick)]
struct Single {
    only: Total,
}

fn inputs() -> Vec<u32> {
    (0..40).map(|n| n * 7 % 11).collect()
}

/// `(a ⊗ b) ⊗ c ≅ a ⊗ (b ⊗ c)`, up to the reshaping of records.
#[test]
fn products_nest_associatively() {
    let make = || Total(0);
    laws::agree(
        Shape {
            machine: Both {
                first: Both {
                    first: make(),
                    second: make(),
                },
                second: make(),
            },
            input: |x: u32| BothFields {
                first: BothFields {
                    first: x,
                    second: x + 1,
                },
                second: x + 2,
            },
            output: |out: BothOut<Both<Total, Total>, Total>| {
                (out.first.first, out.first.second, out.second)
            },
            observe: |m: &Both<Both<Total, Total>, Total>| {
                let BothFields { first, second } = m.reading();
                (first.first, first.second, second)
            },
        },
        Shape {
            machine: Both {
                first: make(),
                second: Both {
                    first: make(),
                    second: make(),
                },
            },
            input: |x: u32| BothFields {
                first: x,
                second: BothFields {
                    first: x + 1,
                    second: x + 2,
                },
            },
            output: |out: BothOut<Total, Both<Total, Total>>| {
                (out.first, out.second.first, out.second.second)
            },
            observe: |m: &Both<Total, Both<Total, Total>>| {
                let BothFields { first, second } = m.reading();
                (first, second.first, second.second)
            },
        },
        &inputs(),
    );
}

/// A record of one machine is that machine.
#[test]
fn a_record_of_one_field_is_that_field() {
    laws::agree(
        Shape {
            machine: Single { only: Total(0) },
            input: |x| SingleFields { only: x },
            output: |out: SingleOut| out.only,
            observe: |m: &Single| m.reading().only,
        },
        Shape {
            machine: Total(0),
            input: |x| x,
            output: |out| out,
            observe: Readout::reading,
        },
        &inputs(),
    );
}

/// A pipe of two totals, shown as nothing: a pipe has no reading of its own, and a field of a record needs one.
struct Chain(Pipe<Total, Total>);

impl Machine for Chain {
    type Clock = Beat;
    type In<'t> = u32;
    type Out = u32;
    fn step(&mut self, tick: Tick<Beat>, x: u32) -> u32 {
        self.0.step(tick, x)
    }
}

impl Reset for Chain {
    fn reset(&mut self) {
        self.0.reset();
    }
}

impl Readout for Chain {
    type Reading = ();
    fn reading(&self) {}
}

/// `(a ▷ b) ⊗ (c ▷ d) = (a ⊗ c) ▷ (b ⊗ d)`.
#[test]
fn pipe_interchanges_with_product() {
    let make = || Total(0);
    laws::agree(
        Shape {
            machine: Both {
                first: Chain(Pipe(make(), make())),
                second: Chain(Pipe(make(), make())),
            },
            input: |x: u32| BothFields {
                first: x,
                second: x + 1,
            },
            output: |out: BothOut<Chain, Chain>| (out.first, out.second),
            observe: |_: &_| (),
        },
        Shape {
            machine: Pipe(
                Both {
                    first: make(),
                    second: make(),
                },
                Both {
                    first: make(),
                    second: make(),
                },
            ),
            input: |x: u32| BothFields {
                first: x,
                second: x + 1,
            },
            output: |out: BothOut<Total, Total>| (out.first, out.second),
            observe: |_: &_| (),
        },
        &inputs(),
    );
}
