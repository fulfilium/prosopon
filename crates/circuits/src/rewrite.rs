//! Circuits that are made from another one: with each call written out, opened so that what is inside them comes out,
//! started again by a truth, and with one definition in the place of another.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::Arc;

use clocked::Clock;

use crate::change::{Change, Renewed};
use crate::circuit::{Call, Circuit, ClockName, Definition, Faces, Node, On, Table, Values};
use crate::layer::{At, Id, Layer, Shape, To};
use crate::set::Set;
use crate::spans::Lengths;
use crate::text::Writes;

impl<S: Set> Table<S> {
    /// Writes the layers of `definition` after those that are here, with the layers `given` in the places of its inputs, and
    /// says where each of its layers went, also those of each definition that it calls. Each has a row for `copies` of the
    /// definition, one after the other. `port` says which layer an input or an output of a call is, from its own node and
    /// the layer that gives it. This is what a call means, and nothing else knows it.
    fn write(
        &mut self,
        definition: &Definition<S>,
        given: &[Id],
        copies: usize,
        port: &mut Port<'_, S>,
    ) -> Went {
        let layers = &definition.table.nodes;
        let mut went = Vec::with_capacity(layers.len());
        let mut calls = definition.table.calls.iter().peekable();
        let (mut own, mut last_call, mut inner) = (vec![], vec![], vec![]);
        for (at, node) in layers.iter().enumerate() {
            while let Some(call) = calls.next_if(|call| call.first == at) {
                let (outputs, went) = self.write_call(call, &went, copies, port);
                last_call = outputs;
                inner.push(went);
            }
            let to = match node.shape() {
                Shape::Input => given[at],
                Shape::Output { call: _, output } => {
                    port(self, wide(node, copies), last_call[output])
                }
                Shape::Is
                | Shape::Choose { .. }
                | Shape::Earlier(_)
                | Shape::Each(..)
                | Shape::Operation => {
                    own.push(at);
                    self.nodes.push(wide(node, copies));
                    Id(self.nodes.len() - 1)
                }
            };
            went.push(to);
        }
        for call in calls {
            inner.push(self.write_call(call, &went, copies, port).1);
        }
        // What a delay hears may be later in the table, so the parts move once each layer has its place.
        for at in own {
            let node = &mut self.nodes[went[at].0];
            node.layer = S::moved(&node.layer, &To(&|part, _| went[part.0]));
        }
        Went {
            layers: went,
            calls: inner,
        }
    }

    /// Writes a call out, and says where its outputs and the layers of its definition went. A name inside a definition stays
    /// with a layer that this call wrote.
    fn write_call(
        &mut self,
        call: &Call<S>,
        went: &[Id],
        copies: usize,
        port: &mut Port<'_, S>,
    ) -> (Vec<Id>, Went) {
        let (definition, copies) = (&call.definition, copies * call.places);
        let inputs = call.inputs.iter().zip(&definition.table.nodes);
        let given = inputs.map(|(input, node)| port(self, wide(node, copies), went[input.0]));
        let given: Vec<Id> = given.collect();
        let first = Id(self.nodes.len());
        let went = self.write(definition, &given, copies, port);
        self.names.extend(
            renamed(&definition.table.names, &|id| went.layers[id.0])
                .into_iter()
                .filter(|(id, _)| *id >= first),
        );
        let outputs = definition.outputs.iter();
        let outputs = outputs.map(|(id, _)| went.layers[id.0]).collect();
        (outputs, went)
    }
}

/// A layer with a row for this many copies.
fn wide<S: Set>(node: &Node<S>, copies: usize) -> Node<S> {
    Node {
        places: node.places * copies,
        ..node.clone()
    }
}

/// Which layer stands for an input or an output of a call in the table that is written.
pub(crate) type Port<'a, S> = dyn FnMut(&mut Table<S>, Node<S>, Id) -> Id + 'a;

/// Where the layers of a definition went when it was written out, and those of each of its calls, in their order.
pub(crate) struct Went {
    pub(crate) layers: Vec<Id>,
    pub(crate) calls: Vec<Went>,
}

/// Which layer of an [opened](Circuit::opened) circuit is each named value of a definition, and of each definition that it
/// calls. It has the shape of [`calls`](Definition::calls): a value is at the numbers of the calls on the way to it and then
/// at its layer, so two calls of one definition are two places.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Inside {
    values: BTreeMap<Id, Id>,
    calls: Vec<Inside>,
}

impl Inside {
    /// For each layer of this definition that has a name in its [equations](Definition::equations), and each output of its
    /// calls, the layer of the opened circuit that is its value. Each of these is an output of the opened circuit. A call at
    /// many places has a place in the row for each copy, those of the first copy first.
    #[must_use]
    pub fn values(&self) -> &BTreeMap<Id, Id> {
        &self.values
    }

    /// One for each of the [`calls`](Definition::calls) of this definition, in their order.
    #[must_use]
    pub fn calls(&self) -> &[Inside] {
        &self.calls
    }

    /// The values of `definition`, which went where `went` says. Those that are not among `outputs` yet are added to them.
    fn of<S: Writes>(
        definition: &Definition<S>,
        went: &Went,
        outputs: &mut Vec<(Id, String)>,
        given: &mut BTreeSet<Id>,
    ) -> Self {
        let mut values = BTreeMap::new();
        for (id, name) in definition.names() {
            let there = went.layers[id.0];
            if given.insert(there) {
                outputs.push((there, name));
            }
            values.insert(id, there);
        }
        // An output of a call that has no name here is a named one of its definition.
        for id in definition.calls().iter().flat_map(Call::outputs) {
            values.insert(id, went.layers[id.0]);
        }
        // After the names that are here, so that a layer is called as its caller calls it.
        let calls = definition.calls().iter().zip(&went.calls);
        let calls = calls.map(|(call, went)| Inside::of(&call.definition, went, outputs, given));
        let calls = calls.collect();
        Inside { values, calls }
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
        self.written(self.definition.written_out_from())
    }

    fn written(&self, (definition, went): (Definition<S>, Went)) -> Self {
        Circuit {
            definition: Arc::new(definition),
            ports: F::moved(&self.ports.0, &self.ports.1, &|id| went.layers[id.0]),
        }
    }
}

impl<S: Writes, F: Faces<S>> Circuit<S, F> {
    /// The circuit [written out](Circuit::written_out), with more outputs: after those that it had, each layer that has a
    /// name in its equations or in those of a definition that it calls. So a program sees what happens inside a call, and it
    /// reads the outputs of the types of `F` as before. Which output is which value, the [`Inside`] says.
    ///
    /// ```
    /// use circuits::{On, numbers::Circuit};
    /// struct Sound;
    /// impl clocked::Clock for Sound {}
    ///
    /// let louder = Circuit::<On<Sound, f32, f32>>::new("louder", ("x", "out"), |_, x| x * 2.0);
    /// let both = Circuit::<On<Sound, f32, f32>>::new("both", ("a", "out"), |p, a| {
    ///     p.call(&louder, a) + p.call(&louder, a + 1.0)
    /// });
    /// let (opened, inside) = both.opened();
    /// let mut sound = clocked::Runner::new(Sound);
    /// assert_eq!(opened.start().step(sound.tick(), 1.0), 6.0);
    ///
    /// let [_, second] = inside.calls() else { panic!() };
    /// let x = louder.inputs().next().expect("louder hears x").0;
    /// let heard = second.values()[&x];
    /// assert!(opened.outputs().any(|(out, _)| out == heard));
    ///
    /// // A call of the opened circuit is a call of the circuit: it gives the outputs of the types.
    /// let outer = Circuit::<On<Sound, f32, f32>>::new("outer", ("a", "out"), |p, a| p.call(&opened, a));
    /// assert_eq!(outer.opened().0.start().step(sound.tick(), 1.0), 6.0);
    /// ```
    #[must_use]
    pub fn opened(&self) -> (Self, Inside) {
        let (mut definition, went) = self.definition.written_out_from();
        let mut given = definition.outputs.iter().map(|(id, _)| *id).collect();
        let inside = Inside::of(&self.definition, &went, &mut definition.outputs, &mut given);
        (self.written((definition, went)), inside)
    }
}

impl<S: Set, F: Faces<S>> Circuit<S, F> {
    /// The circuit with the new definition of `change` in the place of the old one in each call, also in the definitions
    /// that it calls, as a change of this circuit. The old definition is each one that is equal to it: the name, the
    /// equations, the names of the signals in them, their clocks and the definitions that they call. A circuit that does
    /// not call it stays as it is. So of two definitions replace the one that calls the other first, because it is another
    /// one after the other is replaced.
    ///
    /// An output of a call is one signal of its caller, whichever definition gives it, so all that the callers keep goes on
    /// when the change is made [in a run](Change::run). The signals that `change` itself names go on in each call.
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
    /// let change = both.replace(&louder(2.0).becomes(&louder(3.0), [].into()));
    /// let mut sound = clocked::Runner::new(Sound);
    /// let mut run = change.circuit().start();
    /// assert_eq!(run.step(sound.tick(), (1.0, 10.0)), 33.0);
    /// ```
    #[must_use]
    pub fn replace<C: Clock, I: Values<S>, O: Values<S>>(
        &self,
        change: &Change<S, On<C, I, O>>,
    ) -> Change<S, F> {
        let (old, new) = (change.old.called(), change.new.called());
        let mut signals = vec![];
        let definition = self.definition.replaced(&old, &new, &mut |calls, call| {
            signals.extend(call.outputs().map(|output| {
                Renewed {
                    calls: calls
                        .split_last()
                        .map_or(vec![], |(_, outer)| outer.to_vec()),
                    old: output,
                    new: output,
                }
            }));
            signals.extend(change.signals.iter().map(|signal| Renewed {
                calls: [calls, &signal.calls].concat(),
                ..*signal
            }));
        });
        Change {
            old: self.clone(),
            new: Circuit {
                definition: Arc::new(definition),
                ports: self.clone().ports,
            },
            signals,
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
    pub(crate) fn written_out_from(&self) -> (Self, Went) {
        self.written_with(&mut |_, _, layer| layer)
    }

    /// The same, with the layer that `port` says for each input and each output of a call.
    pub(crate) fn written_with(&self, port: &mut Port<'_, S>) -> (Self, Went) {
        let table = &self.table;
        let mut written = Table::new();
        let inputs = table.nodes.iter();
        let inputs = inputs.take_while(|node| matches!(node.shape(), Shape::Input));
        written.nodes.extend(inputs.cloned());
        let given: Vec<Id> = (0..written.nodes.len()).map(Id).collect();
        let went = written.write(self, &given, 1, port);
        let to = |id: Id| went.layers[id.0];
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

    /// This one, with `new` called wherever `old` was, also by the other definitions that it calls. `each` hears of each of
    /// these calls, with the numbers of the calls on the way to it and its own.
    fn replaced(
        &self,
        old: &Self,
        new: &Arc<Self>,
        each: &mut dyn FnMut(&[usize], &Call<S>),
    ) -> Self {
        let mut replaced = self.clone();
        for (at, call) in replaced.table.calls.iter_mut().enumerate() {
            call.definition = if *call.definition == *old {
                each(&[at], call);
                new.clone()
            } else {
                let mut each = |calls: &[usize], call: &_| each(&[&[at], calls].concat(), call);
                Arc::new(call.definition.replaced(old, new, &mut each))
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
