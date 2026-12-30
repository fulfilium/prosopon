//! A compiled circuit gives the bits of the run, however its ticks are cut into blocks.

use std::ops::Range;

use proptest::prelude::*;

use super::engine::Plays;
use super::grow::{self, Calls, Drawn, Tape, Told, Two};
use super::{Heard, TICKS, choices, clocks, history};
use crate::circuit::{Circuit, ClockName};
use crate::layer::Id;
use crate::numbers::Numbers;
use crate::set::Answers;
use crate::wasm::{Before, Begins, Blocks, Compiled, Lane};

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
    let definitions = circuit.definition.all();
    let mut calls = definitions.iter().flat_map(|one| one.calls());
    // The compiler does not read these yet.
    prop_assume!(calls.all(|call| call.places == 1));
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
