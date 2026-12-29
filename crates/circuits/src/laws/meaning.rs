//! The meaning of a circuit: each layer is a function of the tick, written here straight from the table of
//! `docs/circuit-language.md` §1. It keeps nothing from one tick to another but what it already knows of the same function.

use std::any::Any;
use std::cell::RefCell;

use super::grow::Grows;
use crate::circuit::{ClockName, Table};
use crate::layer::{All, At, Id, Layer};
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
        self.meaning.at(part, self.place, self.tick)
    }

    pub fn all<K: Kind<S>>(&self, part: All<K>) -> Vec<K> {
        let places = 0..self.meaning.table.node(part.id()).places;
        places
            .map(|place| self.meaning.at(part, place, self.tick))
            .collect()
    }

    /// `operations` of the work of this layer are done.
    pub fn did(&self, operations: usize) {
        self.meaning.did.borrow_mut()[self.id.0] += operations;
    }
}

/// The value of each place at each tick of a clock, once it is known. A value is the layer that is always it.
type Known<S> = Vec<Option<<S as Set>::Layers>>;

pub struct Meaning<'a, S: Grows> {
    table: &'a Table<S>,
    /// The clock of each tick, in the order in which they come.
    order: &'a [ClockName],
    known: RefCell<Vec<Known<S>>>,
    /// The operations that were done for each layer.
    did: RefCell<Vec<usize>>,
}

impl<'a, S: Grows> Meaning<'a, S> {
    /// `inputs` gives an input in a place at a tick of its clock.
    pub fn new(
        table: &'a Table<S>,
        order: &'a [ClockName],
        inputs: impl Fn(Id, usize, usize) -> S::Layers,
    ) -> Self {
        let known = table.nodes.iter().enumerate().map(|(id, node)| {
            let (id, places) = (Id(id), node.places);
            let ticks = order.iter().filter(|clock| **clock == node.clock).count();
            let input = table.is_input(id);
            let known = |at| input.then(|| inputs(id, at % places, at / places));
            (0..ticks * places).map(known).collect()
        });
        Meaning {
            table,
            order,
            known: RefCell::new(known.collect()),
            did: RefCell::new(vec![0; table.nodes.len()]),
        }
    }

    /// The layer `id` in each place at a tick of its clock.
    pub fn row(&self, id: Id, tick: usize) -> Vec<S::Layers> {
        let places = 0..self.table.node(id).places;
        places.map(|place| self.value(id, place, tick)).collect()
    }

    /// How many operations the layer took so far.
    pub fn did(&self, id: Id) -> usize {
        self.did.borrow()[id.0]
    }

    fn value(&self, id: Id, place: usize, tick: usize) -> S::Layers {
        let node = self.table.node(id);
        let at = tick * node.places + place;
        let known = self.known.borrow()[id.0][at].clone();
        known.unwrap_or_else(|| {
            let there = There {
                meaning: self,
                id,
                place,
                tick,
            };
            let value = S::answer(&node.layer, WorkedOut(there));
            self.known.borrow_mut()[id.0][at] = Some(value.clone());
            value
        })
    }

    fn at<K: Kind<S>, Heard>(&self, at: At<K, Heard>, place: usize, tick: usize) -> K {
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
            Layer::Input => unreachable!("the inputs are known"),
            Layer::Output { .. } => unreachable!("the meaning is of a circuit written out"),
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
                    ticks => meaning.at(*of, there.place, ticks - 1),
                }
            }
            Layer::Each(one) => meaning.at(*one, 0, tick),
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
        | Layer::Each(_)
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
