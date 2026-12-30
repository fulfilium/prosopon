//! Circuits that are made from another one: with each call written out, started again by a truth, and with one definition
//! in the place of another.

use std::fmt;
use std::sync::Arc;

use clocked::Clock;

use crate::circuit::{Call, Circuit, ClockName, Definition, Faces, Node, On, Table, Values};
use crate::layer::{At, Id, Layer, Shape, To};
use crate::set::Set;
use crate::spans::Lengths;

impl<S: Set> Table<S> {
    /// Writes the layers of `definition` after those that are here, with the layers `given` in the places of its inputs, and
    /// says where each of its layers went. Each has a row for `copies` of the definition, one after the other. This is what a
    /// call means, and nothing else knows it.
    fn write(&mut self, definition: &Definition<S>, given: &[Id], copies: usize) -> Vec<Id> {
        let layers = &definition.table.nodes;
        let mut went = Vec::with_capacity(layers.len());
        let mut calls = definition.table.calls.iter().peekable();
        let (mut own, mut last_call) = (vec![], vec![]);
        for (at, node) in layers.iter().enumerate() {
            while let Some(call) = calls.next_if(|call| call.first == at) {
                last_call = self.write_call(call, &went, copies);
            }
            let to = match node.shape() {
                Shape::Input => given[at],
                Shape::Output { call: _, output } => last_call[output],
                Shape::Is
                | Shape::Choose { .. }
                | Shape::Earlier(_)
                | Shape::Each(..)
                | Shape::Operation => {
                    own.push(at);
                    self.nodes.push(Node {
                        places: node.places * copies,
                        ..node.clone()
                    });
                    Id(self.nodes.len() - 1)
                }
            };
            went.push(to);
        }
        for call in calls {
            self.write_call(call, &went, copies);
        }
        // What a delay hears may be later in the table, so the parts move once each layer has its place.
        for at in own {
            let node = &mut self.nodes[went[at].0];
            node.layer = S::moved(&node.layer, &To(&|part, _| went[part.0]));
        }
        went
    }

    /// Writes a call out, and says where its outputs went. A name inside a definition stays with a layer that this call wrote.
    fn write_call(&mut self, call: &Call<S>, went: &[Id], copies: usize) -> Vec<Id> {
        let first = Id(self.nodes.len());
        let given: Vec<Id> = call.inputs.iter().map(|input| went[input.0]).collect();
        let definition = &call.definition;
        let went = self.write(definition, &given, copies * call.places);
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
        let (definition, went) = self.definition.written_out_from();
        Circuit {
            definition: Arc::new(definition),
            ports: F::moved(&self.ports.0, &self.ports.1, &|id| went[id.0]),
        }
    }
}

impl<S: Set, F: Faces<S>> Circuit<S, F> {
    /// The circuit with `new` in the place of `old` in each call, also in the definitions that it calls. `old` is each
    /// definition that is equal to it: the name, the equations, the names of the signals in them, their clocks and the
    /// definitions that they call. A circuit that does not call it stays as it is. So of two definitions replace the one that calls the other
    /// first, because it is another one after the other is replaced.
    ///
    /// [`restart`](Circuit::restart) gives a definition with a delay one more input, which makes it another one, so replace
    /// first.
    ///
    /// ```
    /// use circuits::{On, numbers::Circuit};
    /// struct Sound;
    /// impl clocked::Clock for Sound {}
    ///
    /// let louder = |by: f32| {
    ///     Circuit::<On<Sound, f32, f32>>::new("louder", ("x", "out"), |_, x| x * by)
    /// };
    /// let both = Circuit::<On<Sound, (f32, f32), f32>>::new("both", (("a", "b"), "out"), |p, (a, b)| {
    ///     p.call(&louder(2.0), a) + p.call(&louder(2.0), b)
    /// });
    /// let mut sound = clocked::Runner::new(Sound);
    /// let mut run = both.replace(&louder(2.0), &louder(3.0)).start();
    /// assert_eq!(run.step(sound.tick(), (1.0, 10.0)), 33.0);
    /// ```
    #[must_use]
    pub fn replace<C: Clock, I: Values<S>, O: Values<S>>(
        &self,
        old: &Circuit<S, On<C, I, O>>,
        new: &Circuit<S, On<C, I, O>>,
    ) -> Self {
        Circuit {
            definition: Arc::new(self.definition.replaced(&old.definition, &new.definition)),
            ports: F::moved(&self.ports.0, &self.ports.1, &|id| id),
        }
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
    /// This one with each call written out, and where each of its layers went.
    pub(crate) fn written_out_from(&self) -> (Self, Vec<Id>) {
        let table = &self.table;
        let mut written = Table::new();
        let inputs = table.nodes.iter();
        let inputs = inputs.take_while(|node| matches!(node.shape(), Shape::Input));
        written.nodes.extend(inputs.cloned());
        let given: Vec<Id> = (0..written.nodes.len()).map(Id).collect();
        let went = written.write(self, &given, 1);
        let to = |id: Id| went[id.0];
        written.names.extend(renamed(&table.names, &to));
        let definition = Definition {
            name: self.name.clone(),
            home: self.home,
            table: written,
            outputs: renamed(&self.outputs, &to),
        };
        (definition, went)
    }

    /// This one, and those that it calls.
    pub(crate) fn all(&self) -> Vec<&Self> {
        let called = self.table.calls.iter();
        let called = called.flat_map(|call| call.definition.all());
        [self].into_iter().chain(called).collect()
    }

    /// This one, with `new` called wherever `old` was, also by the other definitions that it calls.
    fn replaced(&self, old: &Self, new: &Arc<Self>) -> Self {
        let mut replaced = self.clone();
        for call in &mut replaced.table.calls {
            call.definition = if *call.definition == *old {
                new.clone()
            } else {
                Arc::new(call.definition.replaced(old, new))
            };
        }
        replaced
    }

    /// Whether it has a state.
    pub(crate) fn holds(&self) -> bool {
        let mut nodes = self.all().into_iter().flat_map(|one| &one.table.nodes);
        nodes.any(Node::is_cut)
    }

    /// The definition started again by a new first input, and where each layer went.
    fn started(&self, clock: ClockName, again: &str) -> (Self, Vec<Id>) {
        // A call that is one copy hears the input itself, and another one hears it in each of its places.
        let spread = |call: &Call<S>| call.places != 1 && call.definition.holds();
        let calls = |at: usize| {
            let calls = self.table.calls.iter();
            calls.filter(move |call| call.first == at)
        };
        let row = |last: &mut usize, (at, node): (usize, &Node<S>)| {
            *last += calls(at).filter(|call| spread(call)).count();
            *last += S::started(node.layer.clone(), At::new(Id(0)), node.places, 0).len();
            Some(Id(*last))
        };
        let nodes = self.table.nodes.iter().enumerate();
        let went: Vec<Id> = nodes.scan(0, row).collect();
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
        let start = |call: &Call<S>, table: &mut Table<S>| {
            let mut inputs: Vec<Id> = call.inputs.iter().map(|input| to(*input)).collect();
            let mut definition = call.definition.clone();
            if definition.holds() {
                definition = Arc::new(definition.started(clock, again).0);
                inputs.insert(0, input.id());
            }
            if spread(call) {
                inputs[0] = Id(table.nodes.len());
                table.nodes.push(Node {
                    clock,
                    places: call.places,
                    layer: S::truth(Layer::Each(input, Lengths::whole(call.places))),
                });
            }
            table.calls.push(Call {
                definition,
                places: call.places,
                first: table.nodes.len(),
                inputs,
            });
        };
        for (at, node) in self.table.nodes.iter().enumerate() {
            calls(at).for_each(|call| start(call, &mut table));
            let layers = S::started(
                S::moved(&node.layer, &To(&|part, _| to(part))),
                input,
                node.places,
                table.nodes.len(),
            );
            let nodes = layers.into_iter().map(|layer| Node { layer, ..*node });
            table.nodes.extend(nodes);
        }
        calls(self.table.nodes.len()).for_each(|call| start(call, &mut table));
        // The last, so that the names of the circuit stay when `again` is one of them.
        table.names.push((input.id(), again.to_owned()));
        let definition = Definition {
            name: self.name.clone(),
            home: self.home,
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
