//! The laws of the language on random programs, for each random order of the ticks of their two clocks.

mod bits;
mod grow;
mod meaning;

use std::cell::RefCell;

use clocked::Runner;
use proptest::prelude::*;
use proptest::test_runner::TestRunner;

use self::bits::row;
use self::grow::{Frame, Port, Sound, Tape, Two, values};
use self::meaning::Meaning;
use crate::layer::{Held, Id, Term};
use crate::program::{ClockName, Node, Program, Table, Values};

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

/// One tick of a run.
struct Heard {
    /// What each layer gives, whichever clock it is on.
    rows: Vec<Vec<u64>>,
    /// What went in at each input of the clock.
    given: Vec<(Id, Vec<u64>)>,
    /// What came out for each output of the clock.
    gave: Vec<(Id, Vec<u64>)>,
}

/// The run at each tick of the order. The inputs are those of `ports`.
fn history(program: &Program<Two>, order: &[bool], ports: &[u32]) -> Vec<Heard> {
    let ((sound_in, frame_in), (sound_out, frame_out)) = &program.ports;
    let (mut sound, mut frame) = (Runner::new(Sound), Runner::new(Frame));
    let (mut run, mut ports) = (program.start(), Tape::new(ports));
    let step = |of_frame: &bool| {
        let port = ports.port();
        let (given, gave) = if *of_frame {
            let out = run.step(frame.tick(), port);
            (values(frame_in, port), values(frame_out, out))
        } else {
            let out = run.step(sound.tick(), port);
            (values(sound_in, port), values(sound_out, out))
        };
        let rows = program.layers().map(|layer| row(run.now(), layer));
        Heard {
            rows: rows.collect(),
            given,
            gave,
        }
    };
    order.iter().map(step).collect()
}

/// The program with a copy of a layer in the place of each use of it for which `written` holds, down through the copies
/// too, until there are `MOST` layers. Answers where each layer went.
fn written_out(program: &Program<Two>, written: impl Fn(Id) -> bool) -> (Program<Two>, Vec<Id>) {
    const MOST: usize = 400;
    struct Copies<'a, W> {
        program: &'a Program<Two>,
        written: W,
        went: Vec<Id>,
        nodes: RefCell<Vec<Node>>,
        /// The delays and crossings of the new table, and which layer each was. Their parts may be later in the table.
        cuts: RefCell<Vec<(Id, Id)>>,
    }
    impl<W: Fn(Id) -> bool> Copies<'_, W> {
        fn put(&self, id: Id) -> Id {
            let node = *self.program.layer(id);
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
                let input = matches!(self.program.layer(part).layer.term(), Some(Term::Input));
                if !input && (self.written)(part) && self.nodes.borrow().len() < MOST {
                    self.put(part)
                } else {
                    self.went[part.0]
                }
            })
        }
    }

    let mut copies = Copies {
        program,
        written,
        went: vec![],
        nodes: RefCell::default(),
        cuts: RefCell::default(),
    };
    for (id, _) in program.layers() {
        let went = copies.put(id);
        copies.went.push(went);
    }
    let mut cut = 0;
    loop {
        let next = copies.cuts.borrow().get(cut).copied();
        let Some((put, was)) = next else { break };
        let layer = copies.parts(program.layer(was).layer);
        copies.nodes.borrow_mut()[put.0].layer = layer;
        cut += 1;
    }
    let Copies { went, nodes, .. } = copies;
    let new = |id: Id| went[id.0];
    let ((sound, frame), (heard, drawn)) = &program.ports;
    let written = Program {
        name: program.name.clone(),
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
    written: impl FnOnce(&Program<Two>, &mut Tape<'_>) -> Box<dyn Fn(Id) -> bool>,
) -> Result<(), TestCaseError> {
    let mut tape = Tape::new(tape);
    let program = grow::two(&mut tape);
    let written = written(&program, &mut tape);
    let (written, went) = written_out(&program, written);
    let (once, often) = (
        history(&program, order, ports),
        history(&written, order, ports),
    );
    for (once, often) in once.iter().zip(&often) {
        for (id, _) in program.layers() {
            prop_assert_eq!(
                &once.rows[id.0],
                &often.rows[went[id.0].0],
                "{:?} of {}",
                id,
                program
            );
        }
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(500))]

    #[test]
    fn a_run_gives_the_meaning(tape in choices(300), order in order(), ports in choices(200)) {
        let program = grow::two(&mut Tape::new(&tape));
        let heard = history(&program, &order, &ports);
        let clocks = clocks(&order);
        // The rows of the ticks of one clock, one for each.
        let ticks = |clock: ClockName| heard.iter().zip(&clocks).filter(move |(_, at)| **at == clock);
        let at = |id: Id, tick: usize| {
            let (heard, _) = ticks(program.layer(id).clock).nth(tick).expect("a tick of the order");
            heard
        };
        let meaning = Meaning::new(&program, &clocks, |id, place, tick| {
            let given = at(id, tick).given.iter().find(|(input, _)| *input == id);
            given.expect("an input of the clock").1[place]
        });
        for (id, node) in program.layers() {
            for tick in 0..ticks(node.clock).count() {
                let meant: Vec<u64> = (0..node.places).map(|place| meaning.bits(id, place, tick)).collect();
                prop_assert_eq!(&at(id, tick).rows[id.0], &meant, "{:?} at its tick {} of {}", id, tick, program);
            }
        }
        for heard in &heard {
            for (id, gave) in &heard.gave {
                prop_assert_eq!(gave, &heard.rows[id.0], "the output {:?} of {}", id, program);
            }
        }
    }

    #[test]
    fn a_definition_takes_the_place_of_its_name(tape in choices(300), order in order(), ports in choices(200)) {
        is_the_same_written_out(&tape, &order, &ports, |program, tape| {
            let used = program.layers().flat_map(|(_, node)| node.layer.parts());
            let defined: Vec<Id> = used.filter(|id| !matches!(program.layer(*id).layer.term(), Some(Term::Input))).collect();
            let name = (!defined.is_empty()).then(|| defined[tape.below(defined.len())]);
            Box::new(move |id| Some(id) == name)
        })?;
    }

    #[test]
    fn a_shared_value_is_its_definition_at_each_use(tape in choices(300), order in order(), ports in choices(200)) {
        is_the_same_written_out(&tape, &order, &ports, |_, _| Box::new(|_| true))?;
    }

    #[test]
    fn a_program_started_again_is_a_new_one(
        tape in choices(300),
        again in prop::collection::vec(prop::bool::weighted(0.15), TICKS),
        ports in choices(200),
    ) {
        let program = grow::one(&mut Tape::new(&tape));
        let restarted = program.restart("again").expect("it has one clock");
        let (mut sound, mut ports) = (Runner::new(Sound), Tape::new(&ports));
        let (mut run, mut new) = (restarted.start(), program.start());
        for again in again {
            if again {
                new = program.start();
            }
            let port = ports.port();
            // The text of a number is its own, with the sign of a zero, and all NaN have one.
            let heard = format!("{:?}", run.step(sound.tick(), (again, port)));
            prop_assert_eq!(heard, format!("{:?}", new.step(sound.tick(), port)), "{}", program);
        }
    }
}

/// How many of 1,000 programs do what the laws are about: a choice goes both ways, a crossing brings a value and then
/// another, and a loop comes back to itself with a value that changes.
#[test]
fn the_random_programs_branch_cross_and_loop() {
    let mut runner = TestRunner::deterministic();
    let (mut branch, mut cross, mut back) = (0, 0, 0);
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
        let program = grow::two(&mut Tape::new(&tape));
        let heard = history(&program, &order, &ports);
        let clocks = clocks(&order);
        let changes = |id: Id| {
            let clock = program.layer(id).clock;
            let mut values = heard
                .iter()
                .zip(&clocks)
                .filter(|(_, at)| **at == clock)
                .map(|(heard, _)| &heard.rows[id.0]);
            let first = values.next();
            values.any(|value| Some(value) != first)
        };
        let comes_back = |id: Id| {
            let (mut seen, mut next) = (vec![], program.layer(id).layer.parts());
            while let Some(part) = next.pop() {
                if !seen.contains(&part) {
                    seen.push(part);
                    next.extend(program.layer(part).layer.parts());
                }
            }
            seen.contains(&id)
        };
        let some = |does: &dyn Fn(Id, Term<(), Id, Id>) -> bool| {
            usize::from(
                program
                    .layers()
                    .any(|(id, node)| node.layer.term().is_some_and(|term| does(id, term))),
            )
        };
        branch += some(&|_, term| matches!(term, Term::Choose { when, .. } if changes(when)));
        cross += some(&|id, term| {
            matches!(term, Term::Earlier { of, .. } if program.layer(of).clock != program.layer(id).clock)
                && changes(id)
        });
        back +=
            some(&|id, term| matches!(term, Term::Earlier { .. }) && comes_back(id) && changes(id));
    }
    println!("of 1,000 programs {branch} branch, {cross} cross and {back} loop");
    assert!(
        branch.min(cross).min(back) > 400,
        "{branch} branch, {cross} cross, {back} loop"
    );
}
