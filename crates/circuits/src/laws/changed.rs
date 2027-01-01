//! A circuit that takes the place of another while it runs gives what the changed equations mean.

use clocked::Runner;
use proptest::prelude::*;

use super::compiled::{a_compiled_circuit_gives_the_bits_of_the_run, order_in_runs};
use super::grow::{self, Calls, DEFINITIONS, Frame, Grows, Sound, Tape, Two};
use super::{TICKS, choices, clocks, history_changed, meaning, ticks, told};
use crate::change::{Change, Renewed};
use crate::circuit::{Circuit, Faces, On};
use crate::delay;
use crate::layer::Id;
use crate::numbers::Numbers;

/// The change from a circuit to one with as many layers, which says each layer with another equation.
fn between<S: Grows, F: Faces<S>>(old: &Circuit<S, F>, new: &Circuit<S, F>) -> Change<S, F> {
    let layers = old.layers().zip(new.layers());
    let others = layers.filter(|((_, one), (_, other))| one != other);
    let signals = others.map(|((id, _), _)| (id, id)).collect();
    old.becomes(new, signals)
}

/// Something else in the place of one equation of the circuit of a tape: one of its own, or one of a definition that it
/// calls or what it gives, and then in each call of it. A definition on each of the two clocks is a change of its own. A
/// circuit of inputs alone has no equation, and stays as it is.
pub(super) fn forth<S: Grows>(tape: &[u32]) -> Vec<Change<S, Two<S>>> {
    let old = grow::two::<S>(&mut Tape::new(tape), Calls::Kept);
    let definitions = old.definition.all();
    let called: Vec<usize> = (0..DEFINITIONS.len())
        .filter(|which| {
            definitions
                .iter()
                .any(|one| *one.name == *DEFINITIONS[*which])
        })
        .collect();
    let mut rest = Tape::new(tape);
    let mut new = grow::two::<S>(&mut rest, Calls::Kept);
    match rest.below(4) {
        0 if !called.is_empty() => {
            let which = called[rest.below(called.len())];
            let sound = |calls| grow::definition::<S, Sound>(tape, (2, calls), which);
            let frame = |calls| grow::definition::<S, Frame>(tape, (2, calls), which);
            let (kept, changed) = (Calls::Kept, Calls::Changed(which));
            let first = old.replace(&between(&sound(kept), &sound(changed)));
            let second = first.new.replace(&between(&frame(kept), &frame(changed)));
            vec![first, second]
        }
        _ => {
            grow::change(&mut new, &mut rest);
            vec![between(&old, &new)]
        }
    }
}

/// The way back of the changes of a circuit. There is none when a delay got an equation that is none: the way back would
/// begin it again, and a circuit whose equations change says nothing of that.
fn back<S: Grows>(forth: &[Change<S, Two<S>>]) -> Vec<Change<S, Two<S>>> {
    let ended = |change: &Change<S, Two<S>>| {
        let (old, new) = (change.old.written_out(), change.new.written_out());
        let mut layers = old.layers().zip(new.layers());
        layers.any(|((_, one), (_, other))| one.is_cut() && !other.is_cut())
    };
    if forth.iter().any(ended) {
        return vec![];
    }
    let signals = |change: &Change<S, Two<S>>| {
        let signals = change.signals.iter().map(|signal| Renewed {
            calls: signal.calls.clone(),
            old: signal.new,
            new: signal.old,
        });
        signals.collect()
    };
    let back = forth.iter().rev().map(|change| Change {
        old: change.new.clone(),
        new: change.old.clone(),
        signals: signals(change),
    });
    back.collect()
}

/// The changes forth before one tick, and those back before a later one.
fn changes<S: Grows>(
    tape: &[u32],
    (from, until): (usize, usize),
) -> Vec<(usize, Change<S, Two<S>>)> {
    let forth = forth::<S>(tape);
    let back = back(&forth);
    let (from, until) = (from.min(until), from.max(until));
    let forth = forth.into_iter().map(|change| (from, change));
    forth
        .chain(back.into_iter().map(|change| (until, change)))
        .collect()
}

pub(super) fn a_change_gives_the_meaning<S: Grows>(
    tape: &[u32],
    order: &[bool],
    ports: &[u32],
    at: (usize, usize),
) -> Result<(), TestCaseError> {
    let changes = changes::<S>(tape, at);
    let circuit = changes[0].1.old.written_out();
    let heard = history_changed(&circuit, &changes, order, ports);
    let clocks = clocks(order);
    let later: Vec<_> = changes
        .iter()
        .map(|(from, change)| (*from, change.new.written_out()))
        .collect();
    let later: Vec<_> = later
        .iter()
        .map(|(from, new)| (*from, &new.definition.table))
        .collect();
    let meaning = meaning(&circuit, &clocks, |id, at| heard[at].given(id)).changed(&later);
    for (id, node) in circuit.layers() {
        for (tick, at) in ticks(&clocks, node.clock).enumerate() {
            prop_assert_eq!(
                &heard[at].rows[id.0],
                &told::<S>(&meaning.row(id, tick)),
                "{:?} at the tick {} of {} that becomes {}",
                id,
                at,
                circuit,
                changes[changes.len() - 1].1.new
            );
        }
    }
    Ok(())
}

/// Whether a delay goes on that hears a signal with another equation.
pub(super) fn goes_on_through<S: Grows>(change: &Change<S, Two<S>>) -> bool {
    let same = change.old.same(&change.new).layers;
    let kept = change.kept();
    kept.iter().any(|(id, _): &(Id, Id)| !same.contains_key(id))
}

/// The layer that gives the first output.
fn given<F: Faces<Numbers>>(circuit: &Circuit<Numbers, F>) -> Id {
    let (given, _) = circuit.outputs().next().expect("an output");
    given
}

/// The random changes name no input as the new equation of a signal, and move no delay into a definition.
#[test]
fn an_input_that_a_definition_gives_is_no_signal_of_the_caller() {
    type Doubled = Circuit<Numbers, On<Sound, f32, f32>>;
    let twice = Doubled::new("twice", ("x", "out"), |_, x| x * 2.0);
    let once = Doubled::new("twice", ("x", "out"), |_, x| x);
    let both = Circuit::<Numbers, On<Sound, f32, (f32, f32)>>::new(
        "both",
        ("a", ("own", "twice")),
        |p, a| (delay(0.0).of(a), delay(0.0).of(p.call(&twice, a))),
    );
    let change = both.replace(&twice.becomes(&once, [(given(&once), given(&twice))].into()));
    let (mut sound, mut run) = (Runner::new(Sound), both.start());
    run.step(sound.tick(), 5.0);
    assert_eq!(change.run(&run).step(sound.tick(), 1.0), (5.0, 10.0));
}

#[test]
fn a_delay_that_moves_into_a_definition_goes_on() {
    type Count = Circuit<Numbers, On<Sound, (), f32>>;
    let by = |step: f32| {
        Count::new("count", ((), "n"), |p, ()| {
            p.feedback(delay(0.0_f32), |n| (n + step, n))
        })
    };
    let (ones, tens) = (by(1.0), by(10.0));
    let called = Count::new("count", ((), "n"), |p, ()| p.call(&tens, ()));
    let (mut sound, mut run) = (Runner::new(Sound), ones.start());
    for _ in 0..5 {
        run.step(sound.tick(), ());
    }
    let change = ones.becomes(&called, [(given(&called), given(&ones))].into());
    let goes_on = change.run(&run).step(sound.tick(), ());
    assert_eq!(goes_on.to_bits(), 5.0_f32.to_bits());
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(500))]

    #[test]
    fn a_compiled_change_gives_the_bits_of_the_run(tape in choices(300), order in order_in_runs(), ports in choices(200), lengths in choices(TICKS), from in 0..TICKS, until in 0..TICKS) {
        let changes = changes::<Numbers>(&tape, (from, until));
        a_compiled_circuit_gives_the_bits_of_the_run(&changes[0].1.old, &changes, &order, &ports, &lengths)?;
    }
}
