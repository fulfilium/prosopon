//! The meaning of a circuit: each layer is a function of the tick, written here straight from the table of
//! `docs/circuit-language.md` §1. It keeps nothing from one tick to another but what it already knows of the same function.

use std::any::Any;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::iter;
use std::rc::Rc;

use super::grow::Grows;
use crate::circuit::{Call, ClockName, Node, Table};
use crate::layer::{All, At, Id, Layer, Shape};
use crate::set::{Ask, Kind, Question, Set};

/// What an operation gives, written without its run.
pub trait Meant<S: Grows, K> {
    fn meant(&self, there: &There<'_, S>) -> K;
}

/// A place at a tick.
#[derive(Clone, Copy)]
pub struct There<'a, S: Grows> {
    meaning: &'a Meaning<'a, S>,
    id: Id,
    place: usize,
    tick: usize,
}

impl<S: Grows> There<'_, S> {
    pub fn at<K: Kind<S>>(&self, part: At<K>) -> K {
        self.meaning.at(&part, self.place, self.tick)
    }

    /// The lengths say where a run begins: after all that are before it. Each copy of a table has the same runs.
    pub fn all<K: Kind<S>>(&self, part: &All<K>) -> Vec<K> {
        let mut lengths = part.runs().lengths().cycle();
        let start: usize = lengths.by_ref().take(self.place).sum();
        let length = lengths.next().expect("each place has a run");
        (start..start + length)
            .map(|place| self.meaning.at(part, place, self.tick))
            .collect()
    }

    /// `operations` of the work of this layer are done.
    pub fn did(&self, operations: usize) {
        self.meaning.known.did.borrow_mut()[self.id.0] += operations;
    }
}

/// The values of a layer at a tick of its clock and in a place. A value is the layer that is always it.
type Values<S> = BTreeMap<(usize, usize), <S as Set>::Layers>;
/// What is known of a call and of its copy in a place.
type Copies<S> = BTreeMap<(usize, usize), Rc<Known<S>>>;

/// What is known of one copy of a table so far.
struct Known<S: Grows> {
    values: RefCell<Vec<Values<S>>>,
    /// The operations that were done for each layer.
    did: RefCell<Vec<usize>>,
    copies: RefCell<Copies<S>>,
}

impl<S: Grows> Known<S> {
    fn new(table: &Table<S>) -> Self {
        Known {
            values: RefCell::new(vec![BTreeMap::new(); table.nodes.len()]),
            did: RefCell::new(vec![0; table.nodes.len()]),
            copies: RefCell::default(),
        }
    }
}

/// Where a table hears its inputs from.
enum Hears<'a, S: Grows> {
    /// An input in a place at a tick of its clock.
    Outside(Box<dyn Fn(Id, usize, usize) -> S::Layers + 'a>),
    /// It is this copy of a call in another table.
    Call {
        caller: &'a Meaning<'a, S>,
        call: &'a Call<S>,
        copy: usize,
    },
}

/// The meaning of a table. A call at many places is as many tables, each with the inputs of its place and with values of
/// its own.
pub struct Meaning<'a, S: Grows> {
    table: &'a Table<S>,
    /// Tables in which some layers have another equation, each from a tick of the order on.
    later: &'a [(usize, &'a Table<S>)],
    /// The clock of each tick, in the order in which they come.
    order: &'a [ClockName],
    hears: Hears<'a, S>,
    known: Rc<Known<S>>,
}

impl<'a, S: Grows> Meaning<'a, S> {
    pub fn new(
        table: &'a Table<S>,
        order: &'a [ClockName],
        inputs: impl Fn(Id, usize, usize) -> S::Layers + 'a,
    ) -> Self {
        Meaning {
            table,
            later: &[],
            order,
            hears: Hears::Outside(Box::new(inputs)),
            known: Rc::new(Known::new(table)),
        }
    }

    /// The meaning of a circuit that is changed: from each of these ticks on, a layer has the equation of that table.
    pub fn changed(self, later: &'a [(usize, &'a Table<S>)]) -> Self {
        Meaning { later, ..self }
    }

    /// The equation of a layer at a tick of its clock. A delay gives an earlier value of the signal that it heard then, and
    /// another first value is none, since its signal has begun.
    fn equation(&self, id: Id, tick: usize) -> &'a Node<S> {
        let node = self.table.node(id);
        let mut ticks = self.order.iter().enumerate();
        let mut ticks = ticks.by_ref().filter(|(_, clock)| **clock == node.clock);
        let (at, _) = ticks.nth(tick).expect("a tick of the order");
        let then = |at: usize| {
            let later = self.later.iter().rev().find(|(from, _)| *from <= at);
            later.map_or(node, |(_, table)| table.node(id))
        };
        let Shape::Earlier(of) = then(at).shape() else {
            return then(at);
        };
        let of = self.table.node(of).clock;
        let heard = self.order[..at].iter().rposition(|clock| *clock == of);
        heard.map_or(node, then)
    }

    fn copy(&self, call: usize, copy: usize) -> Meaning<'_, S> {
        let (at, call) = ((call, copy), &self.table.calls[call]);
        let table = &call.definition.table;
        let mut copies = self.known.copies.borrow_mut();
        let known = copies
            .entry(at)
            .or_insert_with(|| Rc::new(Known::new(table)));
        Meaning {
            table,
            later: &[],
            order: self.order,
            known: known.clone(),
            hears: Hears::Call {
                caller: self,
                call,
                copy,
            },
        }
    }

    /// The layer `id` in each place at a tick of its clock.
    pub fn row(&self, id: Id, tick: usize) -> Vec<S::Layers> {
        let places = 0..self.table.node(id).places;
        places.map(|place| self.value(id, place, tick)).collect()
    }

    /// How many operations all ticks of `clock` take, in the calls too.
    pub fn did(&self, clock: ClockName) -> usize {
        let ticks = 0..self.order.iter().filter(|of| **of == clock).count();
        let nodes = self.table.nodes.iter().enumerate();
        let layers: Vec<Id> = nodes
            .filter(|(_, node)| node.clock == clock)
            .map(|(id, _)| Id(id))
            .collect();
        for tick in ticks {
            for id in &layers {
                self.row(*id, tick);
            }
        }
        let own: usize = layers.iter().map(|id| self.known.did.borrow()[id.0]).sum();
        let calls = self.table.calls.iter().enumerate();
        let copies = calls.flat_map(|(at, call)| (0..call.places).map(move |copy| (at, copy)));
        let called: usize = copies
            .map(|(call, copy)| self.copy(call, copy).did(clock))
            .sum();
        own + called
    }

    fn value(&self, id: Id, place: usize, tick: usize) -> S::Layers {
        let known = self.known.values.borrow()[id.0]
            .get(&(tick, place))
            .cloned();
        known.unwrap_or_else(|| {
            let value = self.worked_out(id, place, tick);
            self.known.values.borrow_mut()[id.0].insert((tick, place), value.clone());
            value
        })
    }

    fn worked_out(&self, id: Id, place: usize, tick: usize) -> S::Layers {
        let node = self.equation(id, tick);
        match (node.shape(), &self.hears) {
            (Shape::Input, Hears::Outside(inputs)) => inputs(id, place, tick),
            (Shape::Input, Hears::Call { caller, call, copy }) => {
                caller.value(call.inputs[id.0], copy * node.places + place, tick)
            }
            (Shape::Output { call, output }, _) => {
                let (output, _) = self.table.calls[call].definition.outputs[output];
                let copies = self.table.calls[call].places;
                let places = node.places / copies;
                self.copy(call, place / places)
                    .value(output, place % places, tick)
            }
            (
                Shape::Is
                | Shape::Choose { .. }
                | Shape::Earlier(_)
                | Shape::Each(..)
                | Shape::Operation,
                _,
            ) => {
                let there = There {
                    meaning: self,
                    id,
                    place,
                    tick,
                };
                S::answer(&node.layer, WorkedOut(there))
            }
        }
    }

    fn at<K: Kind<S>, Heard>(&self, at: &At<K, Heard>, place: usize, tick: usize) -> K {
        let value = S::answer(&self.value(at.id(), place, tick), Value);
        *value.downcast().expect("a layer has one kind")
    }

    /// How many ticks `from` made before the tick `t` of `clock`.
    fn before(&self, clock: ClockName, t: usize, from: ClockName) -> usize {
        let mut ticks = self
            .order
            .iter()
            .enumerate()
            .filter(|(_, of)| **of == clock);
        let (here, _) = ticks.nth(t).expect("a tick of the order");
        self.order[..here].iter().filter(|of| **of == from).count()
    }
}

/// The value of a layer in a place at a tick.
pub struct WorkedOut<'a, S: Grows>(There<'a, S>);

impl<S: Grows> Question<S> for WorkedOut<'_, S> {
    type Answer = S::Layers;
}

impl<S: Grows, K: Kind<S>> Ask<S, K> for WorkedOut<'_, S>
where
    K::Operation: Meant<S, K>,
{
    fn ask(self, layer: &Layer<S, K>) -> S::Layers {
        let WorkedOut(there) = self;
        let There { meaning, tick, .. } = there;
        K::held(Layer::Is(match layer {
            Layer::Is(value) => value.clone(),
            Layer::Input | Layer::Output { .. } => unreachable!("another table has its value"),
            Layer::Choose {
                when,
                then,
                otherwise,
            } => {
                there.did(1);
                if there.at(*when) {
                    there.at(*then)
                } else {
                    there.at(*otherwise)
                }
            }
            Layer::Earlier { first, of } => {
                let clock = |id| meaning.table.node(id).clock;
                match meaning.before(clock(there.id), tick, clock(of.id())) {
                    0 => first.clone(),
                    ticks => meaning.at(of, there.place, ticks - 1),
                }
            }
            Layer::Each(one, runs) => {
                let lengths = runs.lengths().cycle().enumerate();
                let mut owners = lengths.flat_map(|(run, length)| iter::repeat_n(run, length));
                let owner = owners.nth(there.place);
                meaning.at(one, owner.expect("each place has a run"), tick)
            }
            Layer::Operation(operation) => operation.meant(&there),
        }))
    }
}

/// The value of a layer that is always it.
pub fn constant<S: Set, K: Kind<S>>(layer: &Layer<S, K>) -> &K {
    match layer {
        Layer::Is(value) => value,
        Layer::Input
        | Layer::Choose { .. }
        | Layer::Earlier { .. }
        | Layer::Each(..)
        | Layer::Operation(_)
        | Layer::Output { .. } => unreachable!("a value is a constant"),
    }
}

/// The value of a constant, whatever its kind.
pub struct Value;

impl<S: Set> Question<S> for Value {
    type Answer = Box<dyn Any>;
}

impl<S: Set, K: Kind<S>> Ask<S, K> for Value {
    fn ask(self, layer: &Layer<S, K>) -> Box<dyn Any> {
        Box::new(constant(layer).clone())
    }
}
