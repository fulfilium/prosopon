//! The laws of the language on random circuits, for each random order of the ticks of their two clocks.

mod grow;
mod meaning;
mod numbers;
mod texts;

use std::cell::RefCell;
use std::sync::Arc;

use clocked::Runner;
use clocked::wiring::Delay;
use proptest::prelude::*;
use proptest::test_runner::TestRunner;

use self::grow::{Changed, Drawn, Frame, Grows, Port, Sound, Tape, Told, Two, told, values};
use self::meaning::Meaning;
use self::texts::Texts;
use crate::circuit::{Circuit, ClockName, Definition, Node, Table, Values};
use crate::layer::{At, Id, Layer, Shape};
use crate::numbers::Numbers;
use crate::set::{Ask, Question, Set};
use crate::store::Store;
use crate::text::Constant;

const TICKS: usize = 48;

fn choices(most: usize) -> impl Strategy<Value = Vec<u32>> {
    prop::collection::vec(any::<u32>(), 1..most)
}

/// Whether each tick is one of `Frame`.
fn order() -> impl Strategy<Value = Vec<bool>> {
    prop::collection::vec(any::<bool>(), TICKS)
}

fn clocks(order: &[bool]) -> Vec<ClockName> {
    let clock = |frame: &bool| {
        if *frame {
            ClockName::of::<Frame>()
        } else {
            ClockName::of::<Sound>()
        }
    };
    order.iter().map(clock).collect()
}

/// The ticks of `clock` in the order of all of them.
fn ticks(clocks: &[ClockName], clock: ClockName) -> impl Iterator<Item = usize> {
    (0..clocks.len()).filter(move |at| clocks[*at] == clock)
}

/// What a store holds for a layer, in each of its places.
pub struct Row<'a, S: Set> {
    store: &'a Store<S>,
    id: Id,
}

impl<S: Set> Question<S> for Row<'_, S> {
    type Answer = Vec<Told>;
}

impl<S: Grows, K: Drawn<S>> Ask<S, K> for Row<'_, S> {
    fn ask(self, _: &Layer<S, K>) -> Vec<Told> {
        let values = self.store.row::<K, _>(At::new(self.id));
        values.iter().map(K::told).collect()
    }
}

/// One tick of a run.
struct Heard<S: Set> {
    /// What each layer gives, whichever clock it is on.
    rows: Vec<Vec<Told>>,
    /// What went in at each input of the clock.
    given: Vec<(Id, Vec<S::Layers>)>,
    /// What came out for each output of the clock.
    gave: Vec<(Id, Vec<Told>)>,
}

impl<S: Set> Heard<S> {
    fn given(&self, input: Id) -> &[S::Layers] {
        let given = self.given.iter().find(|(id, _)| *id == input);
        &given.expect("an input of the clock").1
    }
}

/// The run at each tick of the order. The inputs are those of `ports`.
fn history<S: Grows>(circuit: &Circuit<S, Two<S>>, order: &[bool], ports: &[u32]) -> Vec<Heard<S>> {
    let ((sound_in, frame_in), (sound_out, frame_out)) = &circuit.ports;
    let (mut sound, mut frame) = (Runner::new(Sound), Runner::new(Frame));
    let (mut run, mut ports) = (circuit.start(), Tape::new(ports));
    let step = |of_frame: &bool| {
        let port = ports.port::<S>();
        let (given, gave) = if *of_frame {
            let out = run.step(frame.tick(), port.clone());
            (values::<S>(frame_in, port), values::<S>(frame_out, out))
        } else {
            let out = run.step(sound.tick(), port.clone());
            (values::<S>(sound_in, port), values::<S>(sound_out, out))
        };
        let rows = circuit.layers().map(|(id, node)| {
            let store = run.now();
            S::answer(&node.layer, Row { store, id })
        });
        Heard {
            rows: rows.collect(),
            given,
            gave: gave
                .into_iter()
                .map(|(id, row)| (id, told::<S>(&row)))
                .collect(),
        }
    };
    order.iter().map(step).collect()
}

/// The circuit with a copy of a layer in the place of each use of it for which `written` holds, down through the copies
/// too, until there are `MOST` layers. Answers where each layer went.
fn written_out<S: Grows>(
    circuit: &Circuit<S, Two<S>>,
    written: impl Fn(Id) -> bool,
) -> (Circuit<S, Two<S>>, Vec<Id>) {
    const MOST: usize = 400;
    struct Copies<'a, S: Grows, W> {
        circuit: &'a Circuit<S, Two<S>>,
        written: W,
        went: Vec<Id>,
        nodes: RefCell<Vec<Node<S>>>,
        /// The delays and crossings of the new table, and which layer each was. Their parts may be later in the table.
        cuts: RefCell<Vec<(Id, Id)>>,
    }
    impl<S: Grows, W: Fn(Id) -> bool> Copies<'_, S, W> {
        fn put(&self, id: Id) -> Id {
            let node = self.circuit.layer(id);
            let copy = if node.is_cut() {
                node.clone()
            } else {
                self.parts(node)
            };
            let mut nodes = self.nodes.borrow_mut();
            let put = Id(nodes.len());
            nodes.push(copy);
            if node.is_cut() {
                self.cuts.borrow_mut().push((put, id));
            }
            put
        }

        fn parts(&self, node: &Node<S>) -> Node<S> {
            node.moved(&|part| {
                let input = self.circuit.definition.table.is_input(part);
                if !input && (self.written)(part) && self.nodes.borrow().len() < MOST {
                    self.put(part)
                } else {
                    self.went[part.0]
                }
            })
        }
    }

    let mut copies = Copies {
        circuit,
        written,
        went: vec![],
        nodes: RefCell::new(vec![]),
        cuts: RefCell::default(),
    };
    for (id, _) in circuit.layers() {
        let went = copies.put(id);
        copies.went.push(went);
    }
    let mut cut = 0;
    loop {
        let next = copies.cuts.borrow().get(cut).copied();
        let Some((put, was)) = next else { break };
        let node = copies.parts(circuit.layer(was));
        copies.nodes.borrow_mut()[put.0] = node;
        cut += 1;
    }
    let Copies { went, nodes, .. } = copies;
    let new = |id: Id| went[id.0];
    let ((sound, frame), (heard, drawn)) = &circuit.ports;
    let written = Circuit {
        definition: Arc::new(Definition {
            name: circuit.definition.name.clone(),
            table: Table {
                nodes: nodes.into_inner(),
                ..Table::new()
            },
            outputs: vec![],
        }),
        ports: (
            (Port::<S>::moved(sound, &new), Port::<S>::moved(frame, &new)),
            (Port::<S>::moved(heard, &new), Port::<S>::moved(drawn, &new)),
        ),
    };
    (written, went)
}

fn is_the_same_written_out<S: Grows>(
    tape: &[u32],
    order: &[bool],
    ports: &[u32],
    written: impl FnOnce(&Circuit<S, Two<S>>, &mut Tape<'_>) -> Box<dyn Fn(Id) -> bool>,
) -> Result<(), TestCaseError> {
    let mut tape = Tape::new(tape);
    let circuit = grow::two::<S>(&mut tape);
    let written = written(&circuit, &mut tape);
    let (written, went) = written_out(&circuit, written);
    let (classes, copies) = (circuit.same(&circuit), circuit.same(&written));
    prop_assert_eq!(
        copies.len(),
        written.layers().count(),
        "a copy is like nothing in {}",
        circuit
    );
    for (id, class) in classes {
        prop_assert_eq!(
            copies[&went[id.0]],
            class,
            "the copy of {:?} of {}",
            id,
            circuit
        );
    }
    let (once, often) = (
        history(&circuit, order, ports),
        history(&written, order, ports),
    );
    for (once, often) in once.iter().zip(&often) {
        for (id, _) in circuit.layers() {
            prop_assert_eq!(
                &once.rows[id.0],
                &often.rows[went[id.0].0],
                "{:?} of {}",
                id,
                circuit
            );
        }
    }
    Ok(())
}

/// The meaning of a circuit that hears `input` of an input at a tick of the order.
fn meaning<'a, 'h, S: Grows>(
    circuit: &'a Circuit<S, Two<S>>,
    clocks: &'a [ClockName],
    input: impl Fn(Id, usize) -> &'h [S::Layers],
) -> Meaning<'a, S>
where
    S::Layers: 'h,
{
    Meaning::new(&circuit.definition.table, clocks, |id, place, tick| {
        let mut ticks = ticks(clocks, circuit.layer(id).clock);
        input(id, ticks.nth(tick).expect("a tick of the order"))[place].clone()
    })
}

fn a_run_gives_the_meaning<S: Grows>(
    tape: &[u32],
    order: &[bool],
    ports: &[u32],
) -> Result<(), TestCaseError> {
    let circuit = grow::two::<S>(&mut Tape::new(tape));
    let heard = history(&circuit, order, ports);
    let clocks = clocks(order);
    let meaning = meaning(&circuit, &clocks, |id, at| heard[at].given(id));
    for (id, node) in circuit.layers() {
        for (tick, at) in ticks(&clocks, node.clock).enumerate() {
            prop_assert_eq!(
                &heard[at].rows[id.0],
                &told::<S>(&meaning.row(id, tick)),
                "{:?} at its tick {} of {}",
                id,
                tick,
                circuit
            );
        }
    }
    for heard in &heard {
        for (id, gave) in &heard.gave {
            prop_assert_eq!(
                gave,
                &heard.rows[id.0],
                "the output {:?} of {}",
                id,
                circuit
            );
        }
    }
    Ok(())
}

fn a_definition_takes_the_place_of_its_name<S: Grows>(
    tape: &[u32],
    order: &[bool],
    ports: &[u32],
) -> Result<(), TestCaseError> {
    is_the_same_written_out::<S>(tape, order, ports, |circuit, tape| {
        let used = circuit.layers().flat_map(|(id, _)| circuit.parts(id));
        let defined: Vec<Id> = used
            .filter(|id| !circuit.definition.table.is_input(*id))
            .collect();
        let name = (!defined.is_empty()).then(|| defined[tape.below(defined.len())]);
        Box::new(move |id| Some(id) == name)
    })
}

fn a_shared_value_is_its_definition_at_each_use<S: Grows>(
    tape: &[u32],
    order: &[bool],
    ports: &[u32],
) -> Result<(), TestCaseError> {
    is_the_same_written_out::<S>(tape, order, ports, |_, _| Box::new(|_| true))
}

/// A circuit beside itself with some inputs changed from some tick on.
struct Change<'a, S: Grows> {
    circuit: &'a Circuit<S, Two<S>>,
    clocks: &'a [ClockName],
    heard: &'a [Heard<S>],
    meaning: Meaning<'a, S>,
}

impl<'a, S: Grows> Change<'a, S> {
    fn new(
        circuit: &'a Circuit<S, Two<S>>,
        clocks: &'a [ClockName],
        (heard, other): (&'a [Heard<S>], &'a [Heard<S>]),
        inputs: &[Id],
        from: usize,
    ) -> Self {
        let meaning = meaning(circuit, clocks, |id, at| {
            let changed = inputs.contains(&id) && at >= from;
            let heard = if changed { other } else { heard };
            heard[at].given(id)
        });
        Change {
            circuit,
            clocks,
            heard,
            meaning,
        }
    }

    /// The ticks at which the change is heard in the layer `id`.
    fn heard(&self, id: Id) -> impl Iterator<Item = usize> {
        let ticks = ticks(self.clocks, self.circuit.layer(id).clock).enumerate();
        ticks
            .filter(move |(tick, at)| {
                self.heard[*at].rows[id.0] != told::<S>(&self.meaning.row(id, *tick))
            })
            .map(|(_, at)| at)
    }
}

fn a_change_is_not_heard_before_its_delay<S: Grows>(
    tape: &[u32],
    order: &[bool],
    ports: &[u32],
    others: &[u32],
    which: prop::sample::Index,
    from: usize,
) -> Result<(), TestCaseError> {
    let circuit = grow::two::<S>(&mut Tape::new(tape));
    let (heard, other) = (
        history(&circuit, order, ports),
        history(&circuit, order, others),
    );
    let clocks = clocks(order);
    let inputs: Vec<Id> = circuit.inputs().map(|(id, _)| id).collect();
    let input = *which.get(&inputs);
    let change = Change::new(&circuit, &clocks, (&heard, &other), &[input], from);
    for (id, _) in circuit.layers() {
        let delay = circuit.delay(input, id);
        if let Some(at) = change.heard(id).next() {
            prop_assert!(
                Delay::After(at as u64) >= Delay::After(from as u64) + delay,
                "{:?} hears {:?} at {} and not after {:?} in {}",
                id,
                input,
                at,
                delay,
                circuit
            );
        }
    }
    Ok(())
}

fn what_is_the_same_has_the_same_value<S: Grows>(
    tape: &[u32],
    order: &[bool],
    ports: &[u32],
) -> Result<(), TestCaseError> {
    let (old, new) = changed::<S>(tape);
    let clocks = clocks(order);
    let (heard, heard_new) = (history(&old, order, ports), history(&new, order, ports));
    prop_assert_eq!(old.same(&old).len(), old.layers().count());
    for (of, heard_of) in [(&old, &heard), (&new, &heard_new)] {
        for (id, first) in old.same(of) {
            for at in ticks(&clocks, of.layer(id).clock) {
                prop_assert_eq!(
                    &heard_of[at].rows[id.0],
                    &heard[at].rows[first.0],
                    "{:?} of {} is {:?} of {}",
                    id,
                    of,
                    first,
                    old
                );
            }
        }
    }
    Ok(())
}

/// The work of a tick is what the meaning does for it, in all of its layers.
fn the_work_is_what_the_meaning_does<S: Grows>(
    tape: &[u32],
    order: &[bool],
    ports: &[u32],
) -> Result<(), TestCaseError> {
    let circuit = grow::two::<S>(&mut Tape::new(tape));
    let heard = history(&circuit, order, ports);
    let clocks = clocks(order);
    let meaning = meaning(&circuit, &clocks, |id, at| heard[at].given(id));
    let sound = (ClockName::of::<Sound>(), circuit.work::<Sound, _>());
    let frame = (ClockName::of::<Frame>(), circuit.work::<Frame, _>());
    for (clock, work) in [sound, frame] {
        let ticks = 0..ticks(&clocks, clock).count();
        let layers = circuit.layers().filter(|(_, node)| node.clock == clock);
        let did = layers.map(|(id, _)| {
            for tick in ticks.clone() {
                meaning.row(id, tick);
            }
            id
        });
        let layers: Vec<Id> = did.collect();
        let did: usize = layers.into_iter().map(|id| meaning.did(id)).sum();
        prop_assert_eq!(did, work * ticks.len(), "on {:?} of {}", clock, circuit);
    }
    Ok(())
}

/// Two circuits with one text give the same.
fn the_text_says_what_a_circuit_gives<S: Grows>(
    tape: &[u32],
    order: &[bool],
    ports: &[u32],
) -> Result<(), TestCaseError> {
    let (old, new) = changed::<S>(tape);
    if old.to_string() == new.to_string() {
        let (heard, heard_new) = (history(&old, order, ports), history(&new, order, ports));
        for (tick, (old_tick, new_tick)) in heard.iter().zip(&heard_new).enumerate() {
            let gave = |tick: &Heard<S>| -> Vec<Vec<Told>> {
                tick.gave.iter().map(|(_, row)| row.clone()).collect()
            };
            prop_assert_eq!(
                gave(old_tick),
                gave(new_tick),
                "at tick {} of {}",
                tick,
                old
            );
        }
    }
    Ok(())
}

/// Two values are the same, and have one text, when they are told the same.
fn what_is_not_the_same_has_two_texts<S: Grows>() {
    fn of<S: Grows, K: Drawn<S> + Constant<S>>() {
        let values: Vec<K> = K::edges()
            .into_iter()
            .chain((0..33).map(K::plain))
            .collect();
        for x in &values {
            for y in &values {
                let one = x.told() == y.told();
                assert_eq!(x.same() == y.same(), one, "{x:?} and {y:?}");
                assert_eq!(x.constant() == y.constant(), one, "{x:?} and {y:?}");
            }
        }
    }
    of::<S, S::Value>();
    of::<S, S::Other>();
}

fn a_circuit_started_again_is_a_new_one<S: Grows>(
    tape: &[u32],
    again: &[bool],
    ports: &[u32],
) -> Result<(), TestCaseError> {
    let circuit = grow::one::<S>(&mut Tape::new(tape));
    let restarted = circuit.restart("again").expect("it has one clock");
    let (mut sound, mut ports) = (Runner::new(Sound), Tape::new(ports));
    let (mut run, mut new) = (restarted.start(), circuit.start());
    for &again in again {
        if again {
            new = circuit.start();
        }
        let port = ports.port::<S>();
        // The text of a number is its own, with the sign of a zero, and all NaN have one.
        let heard = format!("{:?}", run.step(sound.tick(), (again, port.clone())));
        prop_assert_eq!(
            heard,
            format!("{:?}", new.step(sound.tick(), port)),
            "{}",
            circuit
        );
    }
    Ok(())
}

/// The circuit of a tape, and the same one with something else in the place of one of its layers. A circuit of inputs alone has
/// no such layer, and stays as it is.
fn changed<S: Grows>(tape: &[u32]) -> (Circuit<S, Two<S>>, Circuit<S, Two<S>>) {
    let old = grow::two::<S>(&mut Tape::new(tape));
    let mut tape = Tape::new(tape);
    let mut new = grow::two::<S>(&mut tape);
    let table = &mut Arc::make_mut(&mut new.definition).table;
    let written: Vec<usize> = (0..table.nodes.len())
        .filter(|at| !table.is_input(Id(*at)))
        .collect();
    if !written.is_empty() {
        let layer = &mut table.nodes[written[tape.below(written.len())]].layer;
        *layer = S::answer(layer, Changed(&mut tape));
    }
    (old, new)
}

/// How many of 500 circuits do what the laws are about: a choice goes both ways, a crossing brings a value and then
/// another, a loop comes back to itself with a value that changes, one change leaves a delay the same and not another, and
/// a change of the inputs is heard in a delay or a crossing as soon as its delay says.
fn the_random_circuits_branch_cross_and_loop<S: Grows>() {
    let mut runner = TestRunner::deterministic();
    let (mut branch, mut cross, mut back, mut split, mut late) = (0, 0, 0, 0, 0);
    for _ in 0..500 {
        let mut sample = |strategy: BoxedStrategy<Vec<u32>>| {
            strategy
                .new_tree(&mut runner)
                .expect("it refuses nothing")
                .current()
        };
        let (tape, ports, others, order) = (
            sample(choices(300).boxed()),
            sample(choices(200).boxed()),
            sample(choices(200).boxed()),
            sample(prop::collection::vec(0..2_u32, TICKS).boxed()),
        );
        let order: Vec<bool> = order.iter().map(|clock| *clock == 1).collect();
        let circuit = grow::two::<S>(&mut Tape::new(&tape));
        let heard = history(&circuit, &order, &ports);
        let clocks = clocks(&order);
        let changes = |id: Id| {
            let clock = circuit.layer(id).clock;
            let mut values = heard
                .iter()
                .zip(&clocks)
                .filter(|(_, at)| **at == clock)
                .map(|(heard, _)| &heard.rows[id.0]);
            let first = values.next();
            values.any(|value| Some(value) != first)
        };
        let comes_back = |id: Id| {
            let (mut seen, mut next) = (vec![], circuit.parts(id));
            while let Some(part) = next.pop() {
                if !seen.contains(&part) {
                    seen.push(part);
                    next.extend(circuit.parts(part));
                }
            }
            seen.contains(&id)
        };
        let some = |does: &dyn Fn(Id, Shape) -> bool| {
            usize::from(circuit.layers().any(|(id, node)| does(id, node.shape())))
        };
        branch += some(&|_, shape| matches!(shape, Shape::Choose { when, .. } if changes(when)));
        cross += some(&|id, shape| {
            matches!(shape, Shape::Earlier(of) if circuit.layer(of).clock != circuit.layer(id).clock)
                && changes(id)
        });
        let (_, new) = changed::<S>(&tape);
        let still = circuit.same(&new);
        let delays = new.layers().filter(|(_, node)| node.is_cut());
        let (kept, lost): (Vec<_>, Vec<_>) = delays.partition(|(id, _)| still.contains_key(id));
        split += usize::from(!kept.is_empty() && !lost.is_empty());
        back +=
            some(&|id, shape| matches!(shape, Shape::Earlier(_)) && comes_back(id) && changes(id));
        let other = history(&circuit, &order, &others);
        let from = TICKS / 3;
        let inputs: Vec<Id> = circuit.inputs().map(|(id, _)| id).collect();
        let change = Change::new(&circuit, &clocks, (&heard, &other), &inputs, from);
        late += some(&|id, shape| {
            let soonest = || change.heard(id).next();
            let delay = || inputs.iter().map(|input| circuit.delay(*input, id)).min();
            matches!(shape, Shape::Earlier(_))
                && soonest().is_some_and(|at| delay() == Some(Delay::After((at - from) as u64)))
        });
    }
    let counts = format!(
        "of 500 circuits {branch} branch, {cross} cross, {back} loop, {split} split and {late} hear late"
    );
    println!("{counts}");
    assert!(
        branch.min(cross).min(back).min(split).min(late) > 150,
        "{counts}"
    );
}

macro_rules! laws {
    ($($name:ident: $set:ty,)+) => {$(
        mod $name {
            use super::*;

            proptest! {
                #![proptest_config(ProptestConfig::with_cases(500))]

                #[test]
                fn a_run_gives_the_meaning(tape in choices(300), order in order(), ports in choices(200)) {
                    super::a_run_gives_the_meaning::<$set>(&tape, &order, &ports)?;
                }

                #[test]
                fn a_definition_takes_the_place_of_its_name(tape in choices(300), order in order(), ports in choices(200)) {
                    super::a_definition_takes_the_place_of_its_name::<$set>(&tape, &order, &ports)?;
                }

                #[test]
                fn a_shared_value_is_its_definition_at_each_use(tape in choices(300), order in order(), ports in choices(200)) {
                    super::a_shared_value_is_its_definition_at_each_use::<$set>(&tape, &order, &ports)?;
                }

                #[test]
                fn a_change_is_not_heard_before_its_delay(tape in choices(300), order in order(), ports in choices(200), others in choices(200), which in any::<prop::sample::Index>(), from in 0..TICKS) {
                    super::a_change_is_not_heard_before_its_delay::<$set>(&tape, &order, &ports, &others, which, from)?;
                }

                #[test]
                fn what_is_the_same_has_the_same_value(tape in choices(300), order in order(), ports in choices(200)) {
                    super::what_is_the_same_has_the_same_value::<$set>(&tape, &order, &ports)?;
                }

                #[test]
                fn the_work_is_what_the_meaning_does(tape in choices(300), order in order(), ports in choices(200)) {
                    super::the_work_is_what_the_meaning_does::<$set>(&tape, &order, &ports)?;
                }

                #[test]
                fn the_text_says_what_a_circuit_gives(tape in choices(300), order in order(), ports in choices(200)) {
                    super::the_text_says_what_a_circuit_gives::<$set>(&tape, &order, &ports)?;
                }

                #[test]
                fn a_circuit_started_again_is_a_new_one(tape in choices(300), again in prop::collection::vec(prop::bool::weighted(0.15), TICKS), ports in choices(200)) {
                    super::a_circuit_started_again_is_a_new_one::<$set>(&tape, &again, &ports)?;
                }
            }

            #[test]
            fn what_is_not_the_same_has_two_texts() {
                super::what_is_not_the_same_has_two_texts::<$set>();
            }

            #[test]
            fn the_random_circuits_branch_cross_and_loop() {
                super::the_random_circuits_branch_cross_and_loop::<$set>();
            }
        }
    )+};
}
laws! {
    of_numbers: Numbers,
    of_texts: Texts,
}
