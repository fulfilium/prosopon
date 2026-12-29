//! Circuits that are made from another one: with each call written out, started again by a truth, and with one definition
//! in the place of another.

use std::fmt;
use std::sync::Arc;

use clocked::Clock;

use crate::circuit::{Call, Circuit, ClockName, Definition, Faces, Node, On, Table, Values};
use crate::layer::{At, Id, Layer, Shape};
use crate::set::Set;

impl<S: Set> Table<S> {
    /// Writes the layers of `definition` after those that are here, with the layers `given` in the places of its inputs, and
    /// says where each of its layers went. This is what a call means, and nothing else knows it.
    fn write(&mut self, definition: &Definition<S>, given: &[Id]) -> Vec<Id> {
        let layers = &definition.table.nodes;
        let mut went = Vec::with_capacity(layers.len());
        let (mut own, mut last_call) = (vec![], vec![]);
        for (at, node) in layers.iter().enumerate() {
            let to = match node.shape() {
                Shape::Input => given[at],
                Shape::Output { call, output } => {
                    if output == 0 {
                        last_call = self.write_call(&definition.table.calls[call], &went);
                    }
                    last_call[output]
                }
                Shape::Is
                | Shape::Choose { .. }
                | Shape::Earlier(_)
                | Shape::Each(_)
                | Shape::Operation => {
                    own.push(at);
                    self.nodes.push(node.clone());
                    Id(self.nodes.len() - 1)
                }
            };
            went.push(to);
        }
        // What a delay hears may be later in the table, so the parts move once each layer has its place.
        for at in own {
            self.nodes[went[at].0] = layers[at].moved(&|part| went[part.0]);
        }
        went
    }

    /// Writes a call out, and says where its outputs went. A name inside a definition stays with a layer that this call wrote.
    fn write_call(&mut self, call: &Call<S>, went: &[Id]) -> Vec<Id> {
        let first = Id(self.nodes.len());
        let given: Vec<Id> = call.inputs.iter().map(|input| went[input.0]).collect();
        let definition = &call.definition;
        let went = self.write(definition, &given);
        self.names.extend(
            renamed(&definition.table.names, &|id| went[id.0])
                .into_iter()
                .filter(|(id, _)| *id >= first),
        );
        definition
            .outputs
            .iter()
            .map(|(id, _)| went[id.0])
            .collect()
    }
}

fn renamed(names: &[(Id, String)], to: &dyn Fn(Id) -> Id) -> Vec<(Id, String)> {
    names
        .iter()
        .map(|(id, name)| (to(*id), name.clone()))
        .collect()
}

impl<S: Set, F: Faces<S>> Circuit<S, F> {
    /// The circuit with the equations of each definition in the place of each of its calls, which is what a call means. A
    /// circuit without calls is this already, with the same layers in the same places.
    #[must_use]
    pub fn written_out(&self) -> Self {
        self.written_out_from().0
    }

    /// The circuit written out, and where each layer of this one went.
    pub(crate) fn written_out_from(&self) -> (Self, Vec<Id>) {
        let Definition {
            name,
            table,
            outputs,
        } = &*self.definition;
        let mut written = Table::new();
        let inputs = table.nodes.iter();
        let inputs = inputs.take_while(|node| matches!(node.shape(), Shape::Input));
        written.nodes.extend(inputs.cloned());
        let given: Vec<Id> = (0..written.nodes.len()).map(Id).collect();
        let went = written.write(&self.definition, &given);
        let to = |id: Id| went[id.0];
        written.names.extend(renamed(&table.names, &to));
        let definition = Definition {
            name: name.clone(),
            table: written,
            outputs: renamed(outputs, &to),
        };
        let circuit = Circuit {
            definition: Arc::new(definition),
            ports: F::moved(&self.ports.0, &self.ports.1, &to),
        };
        (circuit, went)
    }
}

/// A circuit has more than one clock.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct TwoClocks;

impl fmt::Display for TwoClocks {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the circuit has more than one clock, and starting again does not reach what a crossing holds")
    }
}

impl std::error::Error for TwoClocks {}

impl<S: Set> Definition<S> {
    /// This one, and those that it calls.
    fn all(&self) -> Vec<&Self> {
        let called = self.table.calls.iter();
        let called = called.flat_map(|call| call.definition.all());
        [self].into_iter().chain(called).collect()
    }

    /// Whether it has a state.
    fn holds(&self) -> bool {
        let mut nodes = self.all().into_iter().flat_map(|one| &one.table.nodes);
        nodes.any(Node::is_cut)
    }

    /// The definition started again by a new first input, and where each layer went.
    fn started(&self, clock: ClockName, again: &str) -> (Self, Vec<Id>) {
        let row = |last: &mut usize, node: &Node<S>| {
            *last += S::started(node.layer.clone(), At::new(Id(0)), 0).len();
            Some(Id(*last))
        };
        let went: Vec<Id> = self.table.nodes.iter().scan(0, row).collect();
        let to = |id: Id| went[id.0];
        let input = At::new(Id(0));
        let mut table = Table {
            nodes: vec![Node {
                clock,
                places: 1,
                layer: S::truth(Layer::Input),
            }],
            names: renamed(&self.table.names, &to),
            calls: vec![],
        };
        for node in &self.table.nodes {
            let layers = S::started(S::moved(&node.layer, &to), input, table.nodes.len());
            let nodes = layers.into_iter().map(|layer| Node { layer, ..*node });
            table.nodes.extend(nodes);
        }
        // The last, so that the names of the circuit stay when `again` is one of them.
        table.names.push((input.id(), again.to_owned()));
        for call in &self.table.calls {
            let inputs = call.inputs.iter().map(|input| to(*input));
            table.calls.push(if call.definition.holds() {
                Call {
                    definition: Arc::new(call.definition.started(clock, again).0),
                    inputs: [input.id()].into_iter().chain(inputs).collect(),
                }
            } else {
                Call {
                    definition: call.definition.clone(),
                    inputs: inputs.collect(),
                }
            });
        }
        let definition = Definition {
            name: self.name.clone(),
            table,
            outputs: renamed(&self.outputs, &to),
        };
        (definition, went)
    }
}

impl<S: Set, C: Clock, I: Values<S>, O: Values<S>> Circuit<S, On<C, I, O>> {
    /// The circuit started again by its new first input: at each tick, what a new one gives that hears its inputs from the
    /// last tick where that input held. It has `if again then x else delay x a` for each `delay x a`, and so has each
    /// definition that it calls.
    ///
    /// # Errors
    /// A circuit with a layer on a second clock, also in a definition that it calls.
    #[expect(
        clippy::type_complexity,
        reason = "the first input is new, and the rest is the circuit's"
    )]
    pub fn restart(&self, again: &str) -> Result<Circuit<S, On<C, (bool, I), O>>, TwoClocks> {
        let clock = ClockName::of::<C>();
        let all = self.definition.all();
        let mut nodes = all.iter().flat_map(|one| &one.table.nodes);
        if nodes.any(|node| node.clock != clock) {
            return Err(TwoClocks);
        }
        let (definition, went) = self.definition.started(clock, again);
        let to = |id: Id| went[id.0];
        let (inputs, outputs) = &self.ports;
        Ok(Circuit {
            definition: Arc::new(definition),
            ports: (
                (At::new(Id(0)), I::moved(inputs, &to)),
                O::moved(outputs, &to),
            ),
        })
    }
}
