//! The laws of the language on random circuits, for each random order of the ticks of their two clocks.

mod bits;
mod grow;
mod meaning;

use std::cell::RefCell;

use clocked::Runner;
use clocked::wiring::Delay;
use proptest::prelude::*;
use proptest::test_runner::TestRunner;

use self::bits::row;
use self::grow::{Drawn, Frame, Port, Sound, Tape, Two, values};
use self::meaning::Meaning;
use crate::circuit::{Circuit, ClockName, Node, Table, Values};
use crate::layer::{Held, Id, Layer, Term};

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

/// One tick of a run.
struct Heard {
    /// What each layer gives, whichever clock it is on.
    rows: Vec<Vec<u64>>,
    /// What went in at each input of the clock.
    given: Vec<(Id, Vec<u64>)>,
    /// What came out for each output of the clock.
    gave: Vec<(Id, Vec<u64>)>,
}

impl Heard {
    fn given(&self, input: Id) -> &[u64] {
        let given = self.given.iter().find(|(id, _)| *id == input);
        &given.expect("an input of the clock").1
    }
}

/// The run at each tick of the order. The inputs are those of `ports`.
fn history(circuit: &Circuit<Two>, order: &[bool], ports: &[u32]) -> Vec<Heard> {
    let ((sound_in, frame_in), (sound_out, frame_out)) = &circuit.ports;
    let (mut sound, mut frame) = (Runner::new(Sound), Runner::new(Frame));
    let (mut run, mut ports) = (circuit.start(), Tape::new(ports));
    let step = |of_frame: &bool| {
        let port = ports.port();
        let (given, gave) = if *of_frame {
            let out = run.step(frame.tick(), port);
            (values(frame_in, port), values(frame_out, out))
        } else {
            let out = run.step(sound.tick(), port);
            (values(sound_in, port), values(sound_out, out))
        };
        let rows = circuit.layers().map(|layer| row(run.now(), layer));
        Heard {
            rows: rows.collect(),
            given,
            gave,
        }
    };
    order.iter().map(step).collect()
}

/// The circuit with a copy of a layer in the place of each use of it for which `written` holds, down through the copies
/// too, until there are `MOST` layers. Answers where each layer went.
fn written_out(circuit: &Circuit<Two>, written: impl Fn(Id) -> bool) -> (Circuit<Two>, Vec<Id>) {
    const MOST: usize = 400;
    struct Copies<'a, W> {
        circuit: &'a Circuit<Two>,
        written: W,
        went: Vec<Id>,
        nodes: RefCell<Vec<Node>>,
        /// The delays and crossings of the new table, and which layer each was. Their parts may be later in the table.
        cuts: RefCell<Vec<(Id, Id)>>,
    }
    impl<W: Fn(Id) -> bool> Copies<'_, W> {
        fn put(&self, id: Id) -> Id {
            let node = *self.circuit.layer(id);
            let layer = if node.layer.kept().is_some() {
                node.layer
            } else {
                self.parts(node.layer)
            };
            let mut nodes = self.nodes.borrow_mut();
            let put = Id(nodes.len());
            nodes.push(Node { layer, ..node });
            if node.layer.kept().is_some() {
                self.cuts.borrow_mut().push((put, id));
            }
            put
        }

        fn parts(&self, layer: Held) -> Held {
            layer.moved(|part| {
                let input = self.circuit.is_input(part);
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
        nodes: RefCell::default(),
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
        let layer = copies.parts(circuit.layer(was).layer);
        copies.nodes.borrow_mut()[put.0].layer = layer;
        cut += 1;
    }
    let Copies { went, nodes, .. } = copies;
    let new = |id: Id| went[id.0];
    let ((sound, frame), (heard, drawn)) = &circuit.ports;
    let written = Circuit {
        name: circuit.name.clone(),
        table: Table {
            nodes: nodes.into_inner(),
            names: vec![],
        },
        outputs: vec![],
        ports: (
            (Port::moved(sound, &new), Port::moved(frame, &new)),
            (Port::moved(heard, &new), Port::moved(drawn, &new)),
        ),
    };
    (written, went)
}

fn is_the_same_written_out(
    tape: &[u32],
    order: &[bool],
    ports: &[u32],
    written: impl FnOnce(&Circuit<Two>, &mut Tape<'_>) -> Box<dyn Fn(Id) -> bool>,
) -> Result<(), TestCaseError> {
    let mut tape = Tape::new(tape);
    let circuit = grow::two(&mut tape);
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

proptest! {
    #![proptest_config(ProptestConfig::with_cases(500))]

    #[test]
    fn a_run_gives_the_meaning(tape in choices(300), order in order(), ports in choices(200)) {
        let circuit = grow::two(&mut Tape::new(&tape));
        let heard = history(&circuit, &order, &ports);
        let clocks = clocks(&order);
        let at = |id: Id, tick: usize| {
            let at = ticks(&clocks, circuit.layer(id).clock).nth(tick);
            &heard[at.expect("a tick of the order")]
        };
        let meaning = Meaning::new(&circuit, &clocks, |id, place, tick| at(id, tick).given(id)[place]);
        for (id, node) in circuit.layers() {
            for tick in 0..ticks(&clocks, node.clock).count() {
                let meant: Vec<u64> = (0..node.places).map(|place| meaning.bits(id, place, tick)).collect();
                prop_assert_eq!(&at(id, tick).rows[id.0], &meant, "{:?} at its tick {} of {}", id, tick, circuit);
            }
        }
        for heard in &heard {
            for (id, gave) in &heard.gave {
                prop_assert_eq!(gave, &heard.rows[id.0], "the output {:?} of {}", id, circuit);
            }
        }
    }

    #[test]
    fn a_definition_takes_the_place_of_its_name(tape in choices(300), order in order(), ports in choices(200)) {
        is_the_same_written_out(&tape, &order, &ports, |circuit, tape| {
            let used = circuit.layers().flat_map(|(_, node)| node.layer.parts());
            let defined: Vec<Id> = used.filter(|id| !circuit.is_input(*id)).collect();
            let name = (!defined.is_empty()).then(|| defined[tape.below(defined.len())]);
            Box::new(move |id| Some(id) == name)
        })?;
    }

    #[test]
    fn a_shared_value_is_its_definition_at_each_use(tape in choices(300), order in order(), ports in choices(200)) {
        is_the_same_written_out(&tape, &order, &ports, |_, _| Box::new(|_| true))?;
    }

    #[test]
    fn a_change_is_not_heard_before_its_delay(
        tape in choices(300),
        order in order(),
        ports in choices(200),
        others in choices(200),
        which in any::<prop::sample::Index>(),
        from in 0..TICKS,
    ) {
        let circuit = grow::two(&mut Tape::new(&tape));
        let (heard, other) = (history(&circuit, &order, &ports), history(&circuit, &order, &others));
        let clocks = clocks(&order);
        let inputs: Vec<Id> = circuit.inputs().map(|(id, _)| id).collect();
        let input = *which.get(&inputs);
        let meaning = Meaning::new(&circuit, &clocks, |id, place, tick| {
            let at = ticks(&clocks, circuit.layer(id).clock).nth(tick).expect("a tick of the order");
            let heard = if id == input && at >= from { &other } else { &heard };
            heard[at].given(id)[place]
        });
        for (id, node) in circuit.layers() {
            let delay = circuit.delay(input, id);
            for (tick, at) in ticks(&clocks, node.clock).enumerate() {
                if Delay::After(at as u64) < Delay::After(from as u64) + delay {
                    let meant: Vec<u64> = (0..node.places).map(|place| meaning.bits(id, place, tick)).collect();
                    prop_assert_eq!(&heard[at].rows[id.0], &meant, "{:?} hears {:?} after {:?} in {}", id, input, delay, circuit);
                }
            }
        }
    }

    #[test]
    fn what_is_the_same_has_the_same_value(tape in choices(300), order in order(), ports in choices(200)) {
        let (old, new) = changed(&tape);
        let clocks = clocks(&order);
        let (heard, heard_new) = (history(&old, &order, &ports), history(&new, &order, &ports));
        prop_assert_eq!(old.same(&old).len(), old.layers().count());
        for (of, heard_of) in [(&old, &heard), (&new, &heard_new)] {
            for (id, first) in old.same(of) {
                for at in ticks(&clocks, of.layer(id).clock) {
                    prop_assert_eq!(
                        &heard_of[at].rows[id.0], &heard[at].rows[first.0],
                        "{:?} of {} is {:?} of {}", id, of, first, old
                    );
                }
            }
        }
    }

    #[test]
    fn a_circuit_started_again_is_a_new_one(
        tape in choices(300),
        again in prop::collection::vec(prop::bool::weighted(0.15), TICKS),
        ports in choices(200),
    ) {
        let circuit = grow::one(&mut Tape::new(&tape));
        let restarted = circuit.restart("again").expect("it has one clock");
        let (mut sound, mut ports) = (Runner::new(Sound), Tape::new(&ports));
        let (mut run, mut new) = (restarted.start(), circuit.start());
        for again in again {
            if again {
                new = circuit.start();
            }
            let port = ports.port();
            // The text of a number is its own, with the sign of a zero, and all NaN have one.
            let heard = format!("{:?}", run.step(sound.tick(), (again, port)));
            prop_assert_eq!(heard, format!("{:?}", new.step(sound.tick(), port)), "{}", circuit);
        }
    }
}

/// The circuit of a tape, and the same one with a constant in the place of one of its layers. A circuit of inputs alone has
/// no such layer, and stays as it is.
fn changed(tape: &[u32]) -> (Circuit<Two>, Circuit<Two>) {
    fn constant<K: Drawn>(tape: &mut Tape<'_>) -> Held {
        K::layer(Term::Is(tape.value()))
    }
    let old = grow::two(&mut Tape::new(tape));
    let mut tape = Tape::new(tape);
    let mut new = grow::two(&mut tape);
    let written: Vec<usize> = (0..old.table.nodes.len())
        .filter(|at| !old.is_input(Id(*at)))
        .collect();
    if !written.is_empty() {
        let layer = &mut new.table.nodes[written[tape.below(written.len())]].layer;
        *layer = match layer {
            Layer::Narrow(_) => constant::<f32>(&mut tape),
            Layer::Wide(_) => constant::<f64>(&mut tape),
            Layer::Truth(_) => constant::<bool>(&mut tape),
        };
    }
    (old, new)
}

/// How many of 1,000 circuits do what the laws are about: a choice goes both ways, a crossing brings a value and then
/// another, a loop comes back to itself with a value that changes, and one change leaves a delay the same and not another.
#[test]
fn the_random_circuits_branch_cross_and_loop() {
    let mut runner = TestRunner::deterministic();
    let (mut branch, mut cross, mut back, mut split) = (0, 0, 0, 0);
    for _ in 0..1000 {
        let mut sample = |strategy: BoxedStrategy<Vec<u32>>| {
            strategy
                .new_tree(&mut runner)
                .expect("it refuses nothing")
                .current()
        };
        let (tape, ports, order) = (
            sample(choices(300).boxed()),
            sample(choices(200).boxed()),
            sample(prop::collection::vec(0..2_u32, TICKS).boxed()),
        );
        let order: Vec<bool> = order.iter().map(|clock| *clock == 1).collect();
        let circuit = grow::two(&mut Tape::new(&tape));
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
            let (mut seen, mut next) = (vec![], circuit.layer(id).layer.parts());
            while let Some(part) = next.pop() {
                if !seen.contains(&part) {
                    seen.push(part);
                    next.extend(circuit.layer(part).layer.parts());
                }
            }
            seen.contains(&id)
        };
        let some = |does: &dyn Fn(Id, Term<(), Id, Id>) -> bool| {
            usize::from(
                circuit
                    .layers()
                    .any(|(id, node)| node.layer.term().is_some_and(|term| does(id, term))),
            )
        };
        branch += some(&|_, term| matches!(term, Term::Choose { when, .. } if changes(when)));
        cross += some(&|id, term| {
            matches!(term, Term::Earlier { of, .. } if circuit.layer(of).clock != circuit.layer(id).clock)
                && changes(id)
        });
        let (_, new) = changed(&tape);
        let still = circuit.same(&new);
        let delays = new.layers().filter(|(_, node)| node.layer.kept().is_some());
        let (kept, lost): (Vec<_>, Vec<_>) = delays.partition(|(id, _)| still.contains_key(id));
        split += usize::from(!kept.is_empty() && !lost.is_empty());
        back +=
            some(&|id, term| matches!(term, Term::Earlier { .. }) && comes_back(id) && changes(id));
    }
    println!("of 1,000 circuits {branch} branch, {cross} cross, {back} loop and {split} split");
    assert!(
        branch.min(cross).min(back).min(split) > 400,
        "{branch} branch, {cross} cross, {back} loop, {split} split"
    );
}
