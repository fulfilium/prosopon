//! A compiled circuit gives the bits of the run, however its ticks are cut into blocks.

use std::collections::BTreeSet;
use std::fmt::Debug;
use std::ops::Range;

use clocked::{Clock, Runner, Tick};
use proptest::prelude::*;
use proptest::test_runner::TestRunner;

use super::engine::Plays;
use super::grow::{self, Calls, Drawn, Tape, Told, Two};
use super::{Heard, TICKS, choices, clocks, history, history_changed, sample, ticks};
use crate::change::Change;
use crate::circuit::{Circuit, ClockName, Face, Faces, On, Only};
use crate::layer::{Id, Shape};
use crate::numbers::Numbers;
use crate::run::Run;
use crate::set::Answers;
use crate::signal::{choose, delay};
use crate::spans::Spans;
use crate::wasm::order::{self, Loop, Order};
use crate::wasm::versions::{Asks, Owner, Version};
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
fn inputs(
    compiled: &Compiled<Numbers, Two<Numbers>>,
    clock: usize,
    heard: &[Heard<Numbers>],
) -> Vec<u8> {
    let record = &compiled.clocks[clock].inputs;
    let tick = |heard: &Heard<Numbers>| {
        let mut bytes = vec![0; record.size];
        for (id, at, _) in &record.rows {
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

pub(super) fn a_compiled_circuit_gives_the_bits_of_the_run(
    circuit: &Circuit<Numbers, Two<Numbers>>,
    changes: &[(usize, Change<Numbers, Two<Numbers>>)],
    order: &[bool],
    ports: &[u32],
    lengths: &[u32],
) -> Result<(), TestCaseError> {
    let heard = history_changed(circuit, changes, order, ports);
    let first = (0, circuit.compile(), circuit.written_out());
    let renewed = changes.iter().map(|(from, change)| {
        let Change { new, .. } = change;
        (*from, new.compile(), new.written_out())
    });
    let circuits: Vec<_> = [first].into_iter().chain(renewed).collect();
    let rows: Vec<_> = changes.iter().map(|(_, change)| change.rows()).collect();
    modules_give_what_was_heard(&circuits, &rows, &heard, &clocks(order), lengths)
}

/// A circuit that plays from a tick on: the tick, its module, and the circuit written out.
pub(super) type Stage = (
    usize,
    Compiled<Numbers, Two<Numbers>>,
    Circuit<Numbers, Two<Numbers>>,
);

/// The same, of modules and of what a run gave that the caller has already. `rows` is what each stage after the first
/// takes from the state of the one before.
pub(super) fn modules_give_what_was_heard(
    circuits: &[Stage],
    rows: &[Vec<(Range<usize>, Range<usize>)>],
    heard: &[Heard<Numbers>],
    clocks: &[ClockName],
    lengths: &[u32],
) -> Result<(), TestCaseError> {
    let loaded: Vec<_> = circuits
        .iter()
        .map(|(_, compiled, _)| Plays::new(compiled))
        .collect();
    for played in [Played::Alone, Played::Blocks, Played::Moved] {
        let mut lengths = Tape::new(lengths);
        let mut old = vec![];
        for (at, (from, compiled, circuit)) in circuits.iter().enumerate() {
            let row =
                |id: Id, memory: &[u8]| row(lane(circuit, id), circuit.layer(id).places, memory);
            let mut plays = loaded[at].fresh();
            prop_assert_eq!(plays.state(), &compiled.state[..]);
            if let Some(change) = at.checked_sub(1) {
                plays.take(&rows[change], &old);
            }
            let end = circuits
                .get(at + 1)
                .map_or(clocks.len(), |(next, ..)| *next);
            for block in blocks(&clocks[*from..end], || match played {
                Played::Alone => 1,
                Played::Blocks | Played::Moved => 1 + lengths.below(9),
            }) {
                let block = from + block.start..from + block.end;
                if let Played::Moved = played {
                    plays = plays.moved();
                }
                let of = |blocks: &Blocks| blocks.clock == clocks[block.start];
                let clock = compiled.clocks.iter().position(of).expect("one of two");
                let inputs = inputs(compiled, clock, &heard[block.clone()]);
                let gave = plays.block(clock, &inputs, block.len());
                let record = &compiled.clocks[clock].outputs;
                for (tick, gave) in block.clone().zip(gave.chunks(record.size)) {
                    for (id, at, _) in &record.rows {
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
                    if clocks[*from..block.end].contains(&circuit.layer(part).clock) {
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
            old = plays.state().to_vec();
        }
    }
    Ok(())
}

/// As [`order`](super::order), but a clock often has several ticks one after another.
pub(super) fn order_in_runs() -> impl Strategy<Value = Vec<bool>> {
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
        let circuit = grow::two::<Numbers>(&mut Tape::new(&tape), Calls::Kept);
        a_compiled_circuit_gives_the_bits_of_the_run(&circuit, &[], &order, &ports, &lengths)?;
    }
}

/// One tick of the clock `C` in the run and in the module, which is given what [`write`](Compiled::write) wrote over bytes
/// that say nothing. What [`read`](Compiled::read) gets out of its outputs is what the run gives, with the same text, so
/// with the same bits but for a NaN.
fn one_tick<C: Clock, P, F>(
    compiled: &Compiled<Numbers, F>,
    run: &mut Run<Numbers, F>,
    plays: &mut Plays<'_, Numbers, F>,
    tick: Tick<C>,
    input: F::Input,
) -> Result<(), TestCaseError>
where
    F: Face<Numbers, C, P>,
    F::Input: Copy + Debug,
    F::Output: Debug,
{
    let number = F::clocks()
        .iter()
        .position(|clock| *clock == ClockName::of::<C>())
        .expect("a face of the circuit");
    let mut bytes = vec![0xff; compiled.clocks[number].inputs.size];
    compiled.write::<C, P>(input, &mut bytes);
    let gave = plays.block(number, &bytes, 1);
    let (read, ran) = (compiled.read::<C, P>(&gave), run.step(tick, input));
    prop_assert_eq!(
        format!("{:?}", read),
        format!("{:?}", ran),
        "of {:?}",
        input
    );
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(100))]

    #[test]
    fn of_values_written_into_random_circuits(
        tape in choices(300),
        order in order_in_runs(),
        given in prop::collection::vec(any::<grow::Port<Numbers>>(), TICKS),
    ) {
        let circuit = grow::two::<Numbers>(&mut Tape::new(&tape), Calls::Kept);
        let compiled = circuit.compile();
        let (mut run, mut plays) = (circuit.start(), Plays::new(&compiled));
        let (mut sound, mut frame) = (Runner::new(grow::Sound), Runner::new(grow::Frame));
        for (framed, given) in order.into_iter().zip(given) {
            if framed {
                one_tick(&compiled, &mut run, &mut plays, frame.tick(), given)?;
            } else {
                one_tick(&compiled, &mut run, &mut plays, sound.tick(), given)?;
            }
        }
    }
}

/// A truth, both kinds of number, rows of 1, 8, 9 and 16 places and tuples inside tuples. The two `[f32; 8]` stand side
/// by side, so rows that changed places would show.
type Fast = On<
    grow::Sound,
    (
        bool,
        (f32, f64),
        ([f32; 8], [f64; 9]),
        ([bool; 9], ([f32; 16], [f32; 8])),
    ),
    (
        (f32, bool),
        [f64; 9],
        ([f32; 8], [f32; 8]),
        ([bool; 16], ([f32; 16], f64)),
    ),
>;
/// The second clock, whose rows go on from tick to tick.
type Slow = On<grow::Frame, (f64, [f32; 9], [bool; 16]), (([f32; 9], [bool; 16]), f64)>;

fn shapes() -> Circuit<Numbers, (Fast, Slow)> {
    let fast = (
        (
            "truth",
            ("narrow", "wide"),
            ("eight", "nine"),
            ("truths", ("sixteen", "other")),
        ),
        (
            ("kept", "not"),
            "twice",
            ("square", "sum"),
            ("above", ("half", "less")),
        ),
    );
    let slow = (
        ("one", "few", "many"),
        (("total", "kept_many"), "square_one"),
    );
    Circuit::<Numbers, (Fast, Slow)>::new("shapes", (fast, slow), |p, (fast, slow)| {
        let (truth, (narrow, wide), (eight, nine), (truths, (sixteen, other))) = fast;
        let (one, few, many) = slow;
        let fast = (
            (
                choose(truth, narrow * narrow, narrow),
                choose(truth, false, true),
            ),
            choose(truths, nine + nine, nine),
            (eight * eight, eight + other),
            (sixteen.above(0.0), (sixteen * 0.5, wide - 1.0)),
        );
        let total = p.feedback(delay(0.0), |total| {
            let total = total + few;
            (total, total)
        });
        let slow = ((total, choose(many, false, true)), one * one);
        (fast, slow)
    })
}

proptest! {
    #[test]
    fn of_values_written_into_circuits_with_types(
        order in order_in_runs(),
        fast in prop::collection::vec(any::<(bool, (f32, f64), ([f32; 8], [f64; 9]), ([bool; 9], ([f32; 16], [f32; 8])))>(), TICKS),
        slow in prop::collection::vec(any::<(f64, [f32; 9], [bool; 16])>(), TICKS),
    ) {
        let circuit = shapes();
        let compiled = circuit.compile();
        let (mut run, mut plays) = (circuit.start(), Plays::new(&compiled));
        let (mut sound, mut frame) = (Runner::new(grow::Sound), Runner::new(grow::Frame));
        for (framed, (fast, slow)) in order.into_iter().zip(fast.into_iter().zip(slow)) {
            if framed {
                one_tick(&compiled, &mut run, &mut plays, frame.tick(), slow)?;
            } else {
                one_tick(&compiled, &mut run, &mut plays, sound.tick(), fast)?;
            }
        }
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

/// Runs a circuit of one number and its module side by side, a tick in each block.
fn agree<F>(circuit: &Circuit<Numbers, F>) -> Result<(), TestCaseError>
where
    F: Face<Numbers, grow::Sound, Only, Input = f32>,
    F::Output: Debug,
{
    let compiled = circuit.compile();
    let (mut run, mut plays) = (circuit.start(), Plays::new(&compiled));
    let mut sound = Runner::new(grow::Sound);
    for x in [0.5, 0.25, 1.0] {
        one_tick(&compiled, &mut run, &mut plays, sound.tick(), x)?;
    }
    Ok(())
}

/// A sum in runs, kept by a delay, and a sum of that in the loop which works out the first one. Each place reads its
/// run's kept value of the tick before, so the loop may not write the new one before the last place that reads it.
#[test]
fn a_loop_reads_what_it_keeps_before_it_writes_it() -> Result<(), TestCaseError> {
    type One = On<grow::Sound, f32, f32>;
    type Called = On<grow::Sound, f32, [f32; 3]>;
    // By halves, each run is read up to where its sum ends. By the first run, the first sum ends before that.
    for read in [[24, 24], [48, 0]] {
        agree(&Circuit::<Numbers, One>::new(
            "late",
            ("x", "total"),
            |p, x| {
                let halves = Spans::<48, 2>::new("half", [24, 24]).expect("forty-eight places");
                let read = Spans::<48, 2>::new("read", read).expect("forty-eight places");
                let sums = x.each::<48>().sums(&halves);
                let kept = p.feedback(delay(0.125), |was| (sums, was));
                kept.along(&read).sum()
            },
        ))?;
    }
    // A call at three places reads by runs of its own, one copy after another. The second copy reads the second kept
    // value up to the place 96, and the second sum ends at 72.
    let spread = Circuit::<Numbers, One>::new("spread", ("y", "sum"), |_, y| y.each::<48>().sum());
    agree(&Circuit::<Numbers, Called>::new(
        "copies",
        ("x", "sums"),
        |p, x| {
            let runs = Spans::<144, 3>::new("part", [64, 8, 72]).expect("144 places");
            let sums = x.each::<144>().sums(&runs);
            let kept = p.feedback(delay(0.125), |was| (sums, was));
            p.call_each(&spread, kept)
        },
    ))?;
    // A layer writes the kept value place by place. The owner at the place 1 is read by a run that begins at the place 24.
    let mut ends = [0; 48];
    (ends[0], ends[1]) = (24, 24);
    agree(&Circuit::<Numbers, One>::new(
        "layer",
        ("x", "total"),
        |p, x| {
            let read = Spans::<48, 48>::new("read", ends).expect("forty-eight places");
            let many = x.each::<48>() * 3.0;
            let kept = p.feedback(delay(0.125), |was| (many, was));
            kept.along(&read).sum()
        },
    ))
}

/// Any number, with the zeros and the NaNs of both signs often.
fn number() -> impl Strategy<Value = f32> {
    const SPECIAL: &[f32] = &[0.0, -0.0, f32::NAN, -f32::NAN];
    prop_oneof![any::<f32>(), prop::sample::select(SPECIAL)]
}

/// What a tick of the circuits with owners is given: a number for each place, two truths for each of four owners, and one
/// for the whole circuit.
type Owned = ([f32; 32], [bool; 4], [bool; 4], bool);

/// The second of the four owners has no place. A loop stops at each run, as their places are many and end at whole eights.
fn owners() -> Spans<96, 4> {
    Spans::new("bank", [24, 0, 40, 32]).expect("ninety-six places")
}

/// Each number that is given, in three places one after another.
fn wide() -> Spans<96, 32> {
    Spans::new("key", [3; 32]).expect("ninety-six places")
}

/// Runs a circuit and its module side by side, and gives what both gave at each tick, compared as the other laws
/// compare numbers: bit for bit, but one NaN for all, as neither Rust nor WebAssembly says which NaN an operation gives.
fn gave_by_both<F>(
    circuit: &Circuit<Numbers, F>,
    given: &[Owned],
    numbers: impl Fn(F::Output) -> Vec<f32>,
) -> Result<Vec<Vec<Told>>, TestCaseError>
where
    F: Face<Numbers, grow::Sound, Only, Input = Owned>,
{
    let compiled = circuit.compile();
    let (mut run, mut plays) = (circuit.start(), Plays::new(&compiled));
    let mut sound = Runner::new(grow::Sound);
    let mut gave = vec![];
    let told = |numbers: Vec<f32>| {
        numbers
            .iter()
            .map(Drawn::<Numbers>::told)
            .collect::<Vec<_>>()
    };
    // Blocks of several ticks, so that a loop finds what an earlier tick of the block left.
    for block in given.chunks(3) {
        let clock = &compiled.clocks[0];
        let mut bytes = vec![0xff; block.len() * clock.inputs.size];
        for (input, record) in block.iter().zip(bytes.chunks_mut(clock.inputs.size)) {
            compiled.write::<grow::Sound, Only>(*input, record);
        }
        let out = plays.block(0, &bytes, block.len());
        for (input, record) in block.iter().zip(out.chunks(clock.outputs.size)) {
            let read = told(numbers(compiled.read::<grow::Sound, Only>(record)));
            let ran = told(numbers(run.step(sound.tick(), *input)));
            prop_assert_eq!(&read, &ran);
            gave.push(ran);
        }
    }
    Ok(gave)
}

type Places = On<
    grow::Sound,
    Owned,
    (
        ([f32; 96], [f32; 4]),
        ([f32; 4], [f32; 4]),
        ([f32; 4], [f32; 32]),
    ),
>;
type Summed = On<grow::Sound, Owned, [f32; 4]>;

/// The sum of work that each owner's truth chooses, place by place, with what else reads such a truth: a choice inside one
/// on another truth, a sum of `+0.0` where the truth does not hold, a row that a delay keeps, and a truth of the whole.
fn chosen_places() -> Circuit<Numbers, Places> {
    let names = (("nested", "sum"), ("plus", "kept"), ("whole", "later"));
    Circuit::<Numbers, Places>::new(
        "places",
        (("x", "a", "b", "w"), names),
        |p, (x, a, b, w)| {
            // A loop without runs, whose delay has a known value while the truth of the whole does not hold.
            let small = (0..6).fold(x, |x, _| x * x + 0.25);
            let later = p.feedback(delay(1.0), |was| (choose(w.each(), small, 0.0), was));
            let owners = owners();
            let x = x.along(&wide());
            let work = (0..6).fold(x, |x, _| x * x + 0.5);
            let (ta, tb) = (a.along(&owners), b.along(&owners));
            // Work of its own, which the inner truth alone can save.
            let inner = (0..6).fold(x, |x, _| x * x - 0.5);
            let nested = choose(ta, choose(tb, inner, x), -0.0);
            let sum = choose(ta, work, -0.0).sums(&owners);
            let plus = choose(ta, work * 2.0, 0.0).sums(&owners);
            let kept = p.feedback(delay(0.0), |kept| {
                let next = choose(ta, kept + work, kept);
                (next, next.sums(&owners))
            });
            let whole = choose(w.each(), work - 1.0, -0.0).sums(&owners);
            ((nested, sum), (plus, kept), (whole, later))
        },
    )
}

/// The same sum, chosen once for each owner.
fn chosen_owners() -> Circuit<Numbers, Summed> {
    Circuit::<Numbers, Summed>::new(
        "owners",
        (("x", "a", "b", "w"), "sum"),
        |_, (x, a, _, _)| {
            let work = (0..6).fold(x.along(&wide()), |x, _| x * x + 0.5);
            choose(a, work.sums(&owners()), -0.0)
        },
    )
}

/// The sum of places that a truth of their owner chooses is the choice on that truth of their sum, bit for bit but for a
/// NaN, where the other side is `-0.0`, a sum of no terms. The module gives what the run gives while it asks each truth,
/// two of them one inside the other.
#[test]
fn a_sum_of_chosen_places_is_the_choice_of_the_sum() {
    let places = chosen_places();
    let written = places.written_out();
    let sizes = sizes(&written.definition.table);
    let order = Order::new(&written.definition, &sizes, ClockName::of::<grow::Sound>());
    let deepest = order.loops().into_iter().flat_map(|looped| {
        let told = looped.versions.told().into_iter();
        told.flat_map(|whole| {
            let mut all = vec![];
            answered(&whole.owners, &mut vec![], &mut all);
            all.into_iter().map(|(answers, _)| answers.len())
        })
    });
    assert!(deepest.max() > Some(1), "two truths are asked");

    let owners = chosen_owners();
    let row = || prop::array::uniform32(number());
    let truths = || any::<[bool; 4]>();
    let given = prop::collection::vec((row(), truths(), truths(), any::<bool>()), 1..12);
    TestRunner::new(ProptestConfig::with_cases(100))
        .run(&given, |given| {
            let four = |four: [f32; 4]| four.to_vec();
            let sums = gave_by_both(&places, &given, |(nested, (plus, kept), (whole, later))| {
                let (nested, sum) = nested;
                let mut all = four(sum);
                all.extend(nested);
                all.extend([plus, kept, whole].into_iter().flat_map(four));
                all.extend(later);
                all
            })?;
            let chosen = gave_by_both(&owners, &given, four)?;
            for (sums, chosen) in sums.iter().zip(&chosen) {
                prop_assert_eq!(&sums[..4], &chosen[..]);
            }
            Ok(())
        })
        .unwrap();
}

/// The order of the function for each clock.
fn orders(circuit: &Circuit<Numbers, Two<Numbers>>) -> Vec<(ClockName, Order)> {
    let sizes = sizes(&circuit.definition.table);
    let of = |clock| (clock, Order::new(&circuit.definition, &sizes, clock));
    Two::<Numbers>::clocks().into_iter().map(of).collect()
}

/// The loops of these, each with its clock.
fn loops(orders: &[(ClockName, Order)]) -> Vec<(ClockName, &Loop)> {
    let all = orders.iter().flat_map(|(clock, order)| {
        let loops = order.loops().into_iter();
        loops.map(|looped| (*clock, looped))
    });
    all.collect()
}

/// How many of 500 circuits have a loop that the law is about: one that tests a truth, one that joins all its places, one
/// that joins several runs of them, one whose runs end at different places for different layers, and one that reads what
/// it keeps itself, from its owners.
#[test]
fn the_random_circuits_test_and_join_in_loops() {
    let mut runner = TestRunner::deterministic();
    let (mut tests, mut all, mut runs, mut maps, mut back) = (0, 0, 0, 0, 0);
    for _ in 0..500 {
        let tape = sample(&mut runner, &choices(300));
        let circuit = grow::two::<Numbers>(&mut Tape::new(&tape), Calls::Kept).written_out();
        let orders = orders(&circuit);
        let loops = loops(&orders);
        let joined = |looped: &Loop| {
            let maps = order::joins(&looped.steps).into_values();
            maps.map(|runs| runs.lengths().collect::<Vec<_>>())
                .collect::<BTreeSet<_>>()
        };
        let some = |does: &dyn Fn(&Loop) -> bool| {
            usize::from(loops.iter().any(|(_, looped)| does(looped)))
        };
        tests += some(&|looped| !order::tested(&looped.steps).is_empty());
        all += some(&|looped| joined(looped).iter().any(|runs| runs.len() == 1));
        runs += some(&|looped| joined(looped).iter().any(|runs| runs.len() > 1));
        maps += some(&|looped| joined(looped).len() > 1);
        let reads_back = |order: &Order, looped: &Loop| {
            let table = &circuit.definition.table;
            let joins = order::joins(&looped.steps);
            let mut heard = joins.keys().flat_map(|join| table.parts(*join));
            heard.any(|part| {
                let owners = order.owned.get(&part);
                owners.is_some_and(|(owners, _)| {
                    let kept = matches!(table.node(*owners).shape(), Shape::Earlier(_));
                    kept && table.parts(*owners).iter().any(|by| joins.contains_key(by))
                })
            })
        };
        back += usize::from(orders.iter().any(|(_, order)| {
            let mut loops = order.loops().into_iter();
            loops.any(|looped| reads_back(order, looped))
        }));
    }
    let counts = format!(
        "of 500 circuits {tests} test a truth in a loop, {all} join all its places there, {runs} join several runs, {maps} have two maps in a loop and {back} read what a loop keeps from its owners"
    );
    println!("{counts}");
    assert!(
        [tests, all, runs, maps].iter().all(|count| *count > 30) && back > 5,
        "{counts}"
    );
}

/// The answers of owners, one after another.
type Said<'a> = Vec<(&'a Owner, bool)>;

/// Each version of a loop, with the answers of the owners that lead to it.
fn answered<'a>(
    asks: &'a Asks<Owner, Version>,
    answers: &mut Said<'a>,
    to: &mut Vec<(Said<'a>, &'a Version)>,
) {
    match asks {
        Asks::Told(version) => to.push((answers.clone(), version)),
        Asks::Ask(owner, next) => {
            for (so, next) in [false, true].into_iter().zip(next.iter()) {
                answers.push((owner, so));
                answered(next, answers, to);
                answers.pop();
            }
        }
    }
}

/// Whether a version of a loop goes past its stretch: it works out no layer of its own there.
fn goes_past(version: &Version) -> bool {
    order::layers(&version.steps).len() == order::joins(&version.steps).len()
}

/// How many of 500 circuits have a loop that asks truths, and what comes of the answers. In a history an owner that is asked
/// changes its truth, and keeps it. A loop goes past a run, and what it leaves there is what a delay keeps, a sum of a run
/// alone, or a sum of others too, and a map has a run without a place. Elsewhere a loop asks a truth of the whole circuit,
/// or works out less of a stretch without going past it.
#[test]
fn the_random_circuits_ask_truths() {
    let mut runner = TestRunner::deterministic();
    let (mut go, mut sleep, mut stay, mut wake) = (0, 0, 0, 0);
    let (mut keep, mut joined, mut added, mut empty) = (0, 0, 0, 0);
    let (mut whole, mut less) = (0, 0);
    for _ in 0..500 {
        let tape = sample(&mut runner, &choices(300));
        let order = sample(&mut runner, &order_in_runs());
        let ports = sample(&mut runner, &choices(200));
        let circuit = grow::two::<Numbers>(&mut Tape::new(&tape), Calls::Kept).written_out();
        let orders = orders(&circuit);
        let loops = loops(&orders);
        let mut versions = vec![];
        for (clock, looped) in &loops {
            for told in looped.versions.told() {
                let mut all = vec![];
                answered(&told.owners, &mut vec![], &mut all);
                versions.extend(
                    all.into_iter()
                        .map(|(answers, version)| (*clock, *looped, answers, version)),
                );
            }
        }
        let some = |does: &dyn Fn(&Loop, &Said, &Version) -> bool| {
            usize::from(
                versions
                    .iter()
                    .any(|(_, looped, answers, version)| does(looped, answers, version)),
            )
        };
        let cuts = circuit.layers().filter(|(_, layer)| layer.is_cut());
        let kept: BTreeSet<Id> = cuts.flat_map(|(id, _)| circuit.parts(id)).collect();
        let past = |answers: &Said, version: &Version| !answers.is_empty() && goes_past(version);
        go += some(&|_, answers, version| past(answers, version));
        keep += some(&|_, answers, version| {
            past(answers, version) && version.left.iter().any(|id| kept.contains(id))
        });
        joined += some(&|_, answers, version| past(answers, version) && !version.joined.is_empty());
        added += some(&|_, answers, version| {
            past(answers, version) && !order::joins(&version.steps).is_empty()
        });
        empty += some(&|_, answers, _| {
            answers
                .iter()
                .any(|(owner, _)| owner.runs.lengths().any(|length| length == 0))
        });
        whole += usize::from(
            loops
                .iter()
                .any(|(_, looped)| !looped.versions.asked().is_empty()),
        );
        less += some(&|looped, answers, version| {
            !answers.is_empty()
                && !goes_past(version)
                && order::layers(&version.steps).len() < order::layers(&looped.steps).len()
        });

        let (heard, clocks) = (history(&circuit, &order, &ports), clocks(&order));
        // The truths that an owner that has places had at one tick of the clock and at the next.
        let mut goes = BTreeSet::new();
        for (clock, _, answers, _) in &versions {
            for (owner, _) in answers {
                let truths: Vec<_> = ticks(&clocks, *clock)
                    .map(|tick| &heard[tick].rows[owner.asks.0])
                    .collect();
                let rests = Drawn::<Numbers>::told(&false);
                for two in truths.windows(2) {
                    let owners = (0..two[0].len()).filter(|at| !owner.runs.run(*at).is_empty());
                    goes.extend(owners.map(|at| [two[0][at] == rests, two[1][at] == rests]));
                }
            }
        }
        sleep += usize::from(goes.contains(&[false, true]));
        stay += usize::from(goes.contains(&[true, true]));
        wake += usize::from(goes.contains(&[true, false]));
    }
    let counts = format!(
        "of 500 circuits {go} go past a run, {sleep} have an owner whose truth turns false, {stay} one where it stays and {wake} one where it turns true, and {keep} leave what a delay keeps, {joined} a sum of the run, {added} a sum of more, {empty} have an empty run, {whole} ask a truth of the whole, {less} work out less of a stretch"
    );
    println!("{counts}");
    assert!(
        [
            go, sleep, stay, wake, keep, joined, added, empty, whole, less
        ]
        .iter()
        .all(|count| *count > 10),
        "{counts}"
    );
}
