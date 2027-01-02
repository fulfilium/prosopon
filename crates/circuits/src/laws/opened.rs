//! An opened circuit gives what the circuit gave, and each value inside its calls is what the definition alone gives when it
//! is given what the call hears.

use std::sync::Arc;

use clocked::Runner;
use proptest::prelude::*;

use super::compiled::{modules_give_what_was_heard, order_in_runs};
use super::grow::{self, Calls, Drawn, Frame, Sound, Tape, Told, Two};
use super::{Row, TICKS, choices, clocks, history, order};
use crate::circuit::{Circuit, ClockName, Definition, Faces, On};
use crate::layer::{At, Id, Layer};
use crate::numbers::Numbers;
use crate::rewrite::{Inside, Went};
use crate::run::{Machine, Run};
use crate::set::{Answers, Ask, Question};
use crate::signal::delay;
use crate::store::Store;

/// Puts the row of one copy into the input of a definition that runs alone.
struct Given<'a> {
    whole: &'a Store<Numbers>,
    heard: Id,
    alone: &'a mut Store<Numbers>,
    input: Id,
    copy: usize,
    places: usize,
}

impl Question<Numbers> for Given<'_> {
    type Answer = ();
}

impl<K: Drawn<Numbers>> Ask<Numbers, K> for Given<'_> {
    fn ask(self, _: &Layer<Numbers, K>) {
        let row = &self.whole.row::<K, _>(&At::new(self.heard))[self.copy * self.places..];
        let alone = self.alone.row_mut(At::new(self.input));
        alone.clone_from_slice(&row[..self.places]);
    }
}

/// One copy of the definition of a call, running alone.
struct Alone {
    machine: Machine<Numbers>,
    /// The layer of the whole that each of its inputs hears.
    hears: Vec<Id>,
    copy: usize,
    /// Each value: its layer in the definition written out alone, and its layer in the opened circuit.
    values: Vec<(Id, Id)>,
}

/// A machine for each copy of each call, however deep, of a definition that `went` and whose values are `inside`.
fn alone(
    definition: &Definition<Numbers>,
    went: &Went,
    inside: &Inside,
    copies: usize,
    all: &mut Vec<Alone>,
) {
    let calls = definition.calls().iter().zip(&went.calls);
    for ((call, inner), inside) in calls.zip(inside.calls()) {
        let copies = copies * call.places;
        let (written, within) = call.definition.written_out_from();
        let written = Arc::new(written);
        let hears: Vec<Id> = call.inputs.iter().map(|id| went.layers[id.0]).collect();
        let values: Vec<(Id, Id)> = inside
            .values()
            .iter()
            .map(|(id, there)| (within.layers[id.0], *there))
            .collect();
        for copy in 0..copies {
            all.push(Alone {
                machine: Machine::new(written.clone()),
                hears: hears.clone(),
                copy,
                values: values.clone(),
            });
        }
        alone(&call.definition, inner, inside, copies, all);
    }
}

fn row(store: &Store<Numbers>, definition: &Definition<Numbers>, id: Id) -> Vec<Told> {
    Numbers::answer(&definition.layer(id).layer, Row { store, id })
}

/// At each tick of `clocks`, which `tick` gives to the run of the opened circuit, each value in the run is that of its
/// definition alone.
fn each_value_is_that_of_its_definition_alone<F: Faces<Numbers>>(
    circuit: &Circuit<Numbers, F>,
    clocks: &[ClockName],
    mut tick: impl FnMut(&mut Run<Numbers, F>, ClockName),
) -> Result<(), TestCaseError> {
    let (opened, inside) = circuit.opened();
    let (_, went) = circuit.definition.written_out_from();
    let mut all = vec![];
    alone(&circuit.definition, &went, &inside, 1, &mut all);
    let mut run = opened.start();
    for (at, &clock) in clocks.iter().enumerate() {
        tick(&mut run, clock);
        for one in &mut all {
            let definition = one.machine.definition().clone();
            for (input, &heard) in one.hears.iter().enumerate() {
                let input = Id(input);
                let node = definition.layer(input);
                let given = Given {
                    whole: run.now(),
                    heard,
                    alone: &mut one.machine.now,
                    input,
                    copy: one.copy,
                    places: node.places,
                };
                Numbers::answer(&node.layer, given);
            }
            one.machine.tick(clock);
            for &(id, there) in &one.values {
                let gave = row(&one.machine.now, &definition, id);
                let whole = row(run.now(), &opened, there);
                prop_assert_eq!(
                    &gave[..],
                    &whole[one.copy * gave.len()..][..gave.len()],
                    "the value {:?} of the copy {} of {} at the tick {} of {}",
                    id,
                    one.copy,
                    definition.name(),
                    at,
                    circuit.name()
                );
            }
        }
    }
    Ok(())
}

fn grown(tape: &[u32]) -> Circuit<Numbers, Two<Numbers>> {
    grow::two::<Numbers>(&mut Tape::new(tape), Calls::Kept)
}

/// A call inside a call, two calls of one definition, and a call at many places.
type Nested = On<Sound, [f32; 3], ([f32; 3], f32)>;

fn nested() -> Circuit<Numbers, Nested> {
    type One = On<Sound, f32, f32>;
    let total = Circuit::<Numbers, One>::new("total", ("x", "all"), |p, x| {
        p.feedback(delay(0.0), |last| {
            let all = (last + x).named("all");
            (all, all)
        })
    });
    let twice = Circuit::<Numbers, One>::new("twice", ("x", "out"), |p, x| {
        let inner = p.call(&total, x).named("inner");
        p.call(&total, inner * 0.5)
    });
    Circuit::<Numbers, Nested>::new("nested", ("x", ("many", "one")), |p, x| {
        let one = p.call(&twice, x.sum());
        (p.call_each(&twice, x), p.call(&twice, one))
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(300))]

    #[test]
    fn of_random_circuits(tape in choices(300), order in order_in_runs(), ports in choices(200), lengths in choices(TICKS)) {
        let circuit = grown(&tape);
        let (opened, _) = circuit.opened();
        // The equation: the layers, the ports and the first outputs of the circuit written out.
        let written = circuit.written_out();
        prop_assert_eq!(&opened.definition.table, &written.definition.table);
        prop_assert!(opened.ports == written.ports);
        prop_assert!(opened.definition.outputs.starts_with(&written.definition.outputs));
        let (plain, with) = (history(&circuit, &order, &ports), history(&opened, &order, &ports));
        for (plain, with) in plain.iter().zip(&with) {
            prop_assert_eq!(&plain.gave, &with.gave);
        }
        // So the module of either gives the run's bits, and they keep the same state.
        let (module, other) = (circuit.compile(), opened.compile());
        prop_assert_eq!((&module.state, &module.kept), (&other.state, &other.kept));
        let clocks = clocks(&order);
        modules_give_what_was_heard(&[(0, module, written)], &[], &plain, &clocks, &lengths)?;
        let written = opened.written_out();
        modules_give_what_was_heard(&[(0, other, written)], &[], &with, &clocks, &lengths)?;
    }

    #[test]
    fn each_value_inside_random_circuits(tape in choices(300), order in order(), ports in choices(200)) {
        let circuit = grown(&tape);
        let (mut ports, mut sound, mut frame) = (Tape::new(&ports), Runner::new(Sound), Runner::new(Frame));
        each_value_is_that_of_its_definition_alone(&circuit, &clocks(&order), |run, clock| {
            let port = ports.port::<Numbers>();
            if clock == ClockName::of::<Frame>() {
                run.step(frame.tick(), port);
            } else {
                run.step(sound.tick(), port);
            }
        })?;
    }

    #[test]
    fn each_value_inside_nested_calls(heard in prop::collection::vec(any::<[f32; 3]>(), 1..TICKS)) {
        let circuit = nested();
        let clocks = vec![ClockName::of::<Sound>(); heard.len()];
        let (mut heard, mut sound) = (heard.into_iter(), Runner::new(Sound));
        each_value_is_that_of_its_definition_alone(&circuit, &clocks, |run, _| {
            run.step(sound.tick(), heard.next().expect("one for each tick"));
        })?;
    }
}
