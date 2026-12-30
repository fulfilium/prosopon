//! A compiled circuit gives the bits of the run, however its ticks are cut into blocks.

use std::collections::BTreeSet;
use std::ops::Range;

use proptest::prelude::*;
use proptest::test_runner::TestRunner;

use super::engine::Plays;
use super::grow::{self, Calls, Drawn, Tape, Told, Two};
use super::{Heard, TICKS, choices, clocks, history, sample};
use crate::circuit::{Circuit, ClockName, Faces, On};
use crate::layer::Id;
use crate::numbers::Numbers;
use crate::set::Answers;
use crate::signal::choose;
use crate::wasm::order::{self, Step};
use crate::wasm::{Before, Begins, Blocks, Compiled, Lane, sizes};

/// How the ticks reach the module. The first of these that fails says which part of the compiler is wrong.
#[derive(Clone, Copy, Debug)]
enum Played {
    /// One tick in each call. If this fails, a layer has the wrong instructions, or the wrong place in the order.
    Alone,
    /// Blocks of random lengths. If only this and the next fail, it is the loop over a block.
    Blocks,
    /// Blocks of random lengths, each in a module that is given the state of the one before. If only this fails, it is what
    /// stands in memory.
    Moved,
}

/// Runs of ticks of one clock, one after another, whose lengths are up to those of `lengths`.
fn blocks(clocks: &[ClockName], mut lengths: impl FnMut() -> usize) -> Vec<Range<usize>> {
    let runs = clocks.chunk_by(|one, next| one == next);
    let (mut blocks, mut start) = (vec![], 0);
    for run in runs {
        let end = start + run.len();
        while start < end {
            let next = end.min(start + lengths());
            blocks.push(start..next);
            start = next;
        }
    }
    blocks
}

fn lane(circuit: &Circuit<Numbers, Two<Numbers>>, id: Id) -> Lane {
    Numbers::answer(&circuit.layer(id).layer, Begins).0
}

/// The values of a row in the memory of a module.
fn row(lane: Lane, places: usize, memory: &[u8]) -> Vec<Told> {
    let value = |bytes: &[u8]| match lane {
        Lane::Truth => {
            let truth = i32::from_le_bytes(bytes.try_into().expect("four bytes"));
            vec![u8::try_from(truth).expect("a truth is 0 or 1")]
        }
        Lane::F32 => f32::from_le_bytes(bytes.try_into().expect("four bytes")).told(),
        Lane::F64 => f64::from_le_bytes(bytes.try_into().expect("eight bytes")).told(),
    };
    let values = memory.chunks_exact(lane.size()).take(places);
    values.map(value).collect()
}

/// What goes into the module at these ticks.
fn inputs(compiled: &Compiled, clock: usize, heard: &[Heard<Numbers>]) -> Vec<u8> {
    let record = &compiled.clocks[clock].inputs;
    let tick = |heard: &Heard<Numbers>| {
        let mut bytes = vec![0; record.size];
        for (id, at) in &record.rows {
            let values = heard.given(*id).iter();
            let values = values.flat_map(|value| match Numbers::answer(value, Begins).1 {
                Before::Constant(value) => value,
                Before::First(_) | Before::Nothing => panic!("a value is given as a constant"),
            });
            for (byte, value) in bytes[*at..].iter_mut().zip(values) {
                *byte = value;
            }
        }
        bytes
    };
    heard.iter().flat_map(tick).collect()
}

fn a_compiled_circuit_gives_the_bits_of_the_run(
    tape: &[u32],
    order: &[bool],
    ports: &[u32],
    lengths: &[u32],
) -> Result<(), TestCaseError> {
    let circuit = grow::two::<Numbers>(&mut Tape::new(tape), Calls::Kept);
    let (heard, clocks) = (history(&circuit, order, ports), clocks(order));
    let (compiled, circuit) = (circuit.compile(), circuit.written_out());
    let row = |id: Id, memory: &[u8]| row(lane(&circuit, id), circuit.layer(id).places, memory);
    for played in [Played::Alone, Played::Blocks, Played::Moved] {
        let mut lengths = Tape::new(lengths);
        let blocks = blocks(&clocks, || match played {
            Played::Alone => 1,
            Played::Blocks | Played::Moved => 1 + lengths.below(9),
        });
        let mut plays = Plays::new(&compiled);
        prop_assert_eq!(plays.state(), &compiled.state[..]);
        for block in blocks {
            if let Played::Moved = played {
                plays = plays.moved();
            }
            let of = |blocks: &Blocks| blocks.clock == clocks[block.start];
            let clock = compiled.clocks.iter().position(of).expect("one of two");
            let inputs = inputs(&compiled, clock, &heard[block.clone()]);
            let gave = plays.block(clock, &inputs, block.len());
            let record = &compiled.clocks[clock].outputs;
            for (tick, gave) in block.clone().zip(gave.chunks(record.size)) {
                for (id, at) in &record.rows {
                    prop_assert_eq!(
                        row(*id, &gave[*at..]),
                        &heard[tick].rows[id.0][..],
                        "{:?}: the output {:?} at the tick {} of the block {:?} of {}",
                        played,
                        id,
                        tick,
                        block,
                        circuit
                    );
                }
            }
            for (id, at) in &compiled.kept {
                let part = circuit.parts(*id)[0];
                if clocks[..block.end].contains(&circuit.layer(part).clock) {
                    prop_assert_eq!(
                        row(*id, &plays.state()[at.clone()]),
                        &heard[block.end - 1].rows[part.0][..],
                        "{:?}: what {:?} keeps after the block {:?} of {}",
                        played,
                        id,
                        block,
                        circuit
                    );
                }
            }
        }
    }
    Ok(())
}

/// As [`order`](super::order), but a clock often has several ticks one after another.
fn order_in_runs() -> impl Strategy<Value = Vec<bool>> {
    prop::collection::vec((any::<bool>(), 1..12_usize), TICKS).prop_map(|runs| {
        let ticks = runs.into_iter();
        let ticks = ticks.flat_map(|(frame, ticks)| std::iter::repeat_n(frame, ticks));
        ticks.take(TICKS).collect()
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(500))]

    #[test]
    fn of_random_circuits(tape in choices(300), order in order_in_runs(), ports in choices(200), lengths in choices(TICKS)) {
        a_compiled_circuit_gives_the_bits_of_the_run(&tape, &order, &ports, &lengths)?;
    }
}

/// The random circuits seldom have a choice between rows without a place that has enough to work out for a test.
#[test]
fn a_choice_between_no_places_compiles() {
    type Empty = On<grow::Sound, [f32; 0], [f32; 0]>;
    let circuit = Circuit::<Numbers, Empty>::new("empty", ("x", "y"), |sheet, x| {
        let worked_out = (0..8).fold(x, |x, _| x * x);
        choose(x.above(sheet.always(0.0)), worked_out, x)
    });
    Plays::new(&circuit.compile());
}

/// The loops of the function for each clock, each with its steps.
fn loops(circuit: &Circuit<Numbers, Two<Numbers>>) -> Vec<Vec<Step>> {
    fn found(steps: Vec<Step>) -> Vec<Vec<Step>> {
        let steps = steps.into_iter();
        let loops = steps.flat_map(|step| match step {
            Step::When(_, _, steps) => found(steps),
            Step::Loop(_, steps) => vec![steps],
            Step::Layer(_) | Step::Joins(_) => vec![],
        });
        loops.collect()
    }
    let table = &circuit.definition.table;
    let outputs = circuit.outputs().map(|(id, _)| id);
    let cuts = circuit.layers().filter(|(_, layer)| layer.is_cut());
    let taken = cuts.flat_map(|(id, _)| circuit.parts(id));
    let roots: Vec<_> = outputs.chain(taken).collect();
    let of = |clock| {
        let on = |id: &Id| circuit.layer(*id).clock == clock;
        let roots = roots.iter().copied().filter(on);
        found(order::steps(table, &sizes(table), roots))
    };
    Two::<Numbers>::clocks().into_iter().flat_map(of).collect()
}

/// How many of 500 circuits have a loop that the law is about: one that tests a truth, one that joins all its places, one
/// that joins several runs of them, and one whose runs end at different places for different layers.
#[test]
fn the_random_circuits_test_and_join_in_loops() {
    let mut runner = TestRunner::deterministic();
    let (mut tests, mut all, mut runs, mut maps) = (0, 0, 0, 0);
    for _ in 0..500 {
        let tape = sample(&mut runner, &choices(300));
        let circuit = grow::two::<Numbers>(&mut Tape::new(&tape), Calls::Kept).written_out();
        let loops = loops(&circuit);
        let joined = |steps: &Vec<Step>| {
            let lengths = |id: &Id| {
                let mut hears = circuit.definition.table.hears(*id).into_iter();
                hears.find_map(|(_, runs)| Some(runs?.lengths().collect::<Vec<_>>()))
            };
            let maps = order::joins(steps);
            maps.iter().filter_map(lengths).collect::<BTreeSet<_>>()
        };
        let some = |does: &dyn Fn(&Vec<Step>) -> bool| usize::from(loops.iter().any(does));
        tests += some(&|steps| !order::tested(steps).is_empty());
        all += some(&|steps| joined(steps).iter().any(|runs| runs.len() == 1));
        runs += some(&|steps| joined(steps).iter().any(|runs| runs.len() > 1));
        maps += some(&|steps| joined(steps).len() > 1);
    }
    let counts = format!(
        "of 500 circuits {tests} test a truth in a loop, {all} join all its places there, {runs} join several runs and {maps} have two maps in a loop"
    );
    println!("{counts}");
    assert!(
        [tests, all, runs, maps].iter().all(|count| *count > 30),
        "{counts}"
    );
}
