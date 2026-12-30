//! One layer of a circuit: a construct of `docs/circuit-language.md` §1 with a layer in the place of each of its parts.

use std::cell::RefCell;
use std::fmt::{self, Debug};
use std::hash::{Hash, Hasher};
use std::marker::PhantomData;

use crate::set::{Kind, Member, Operation, Set};

/// A layer of a circuit's table, whatever its kind. It belongs to the circuit that gave it: a circuit with calls and the
/// same one [written out](crate::Circuit::written_out) are two.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Id(pub(crate) usize);

/// A layer whose values are of the kind `K`, for an operation that hears it in its own place, or in all places when it is
/// an [`All`].
pub struct At<K, Heard = OnePlace>(Id, PhantomData<fn() -> (K, Heard)>);

/// A layer that an operation hears in all places.
pub type All<K> = At<K, EveryPlace>;

pub enum OnePlace {}
pub enum EveryPlace {}

impl<K> At<K> {
    pub(crate) fn new(id: Id) -> Self {
        At(id, PhantomData)
    }

    pub(crate) fn all(self) -> All<K> {
        At(self.0, PhantomData)
    }
}

impl<K, Heard> At<K, Heard> {
    #[must_use]
    pub fn id(self) -> Id {
        self.0
    }

    /// Where `to` puts it.
    #[must_use]
    pub fn moved(self, to: &dyn Fn(Id) -> Id) -> Self {
        At(to(self.0), PhantomData)
    }
}

impl<K, Heard> Clone for At<K, Heard> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<K, Heard> Copy for At<K, Heard> {}

impl<K, Heard> Debug for At<K, Heard> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl<K, Heard> PartialEq for At<K, Heard> {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl<K, Heard> Eq for At<K, Heard> {}

impl<K, Heard> Hash for At<K, Heard> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.hash(state);
    }
}

/// A layer whose values are of the kind `K` of the set `S`: the wiring, and the set's operations that give a `K`. Two are
/// equal when they are written the same.
#[derive(Clone, Debug)]
pub enum Layer<S: Set, K: Kind<S>> {
    Is(K),
    Input,
    Choose {
        when: At<bool>,
        then: At<K>,
        otherwise: At<K>,
    },
    /// `of` at the last tick of its clock before this one: a `delay` when it is on the clock of this layer, and else a
    /// `latest`.
    Earlier {
        first: K,
        of: At<K>,
    },
    /// One value for each place.
    Each(At<K>),
    Operation(K::Operation),
    /// An output of a call, both by their places in the table.
    Output {
        call: usize,
        output: usize,
    },
}

/// The wiring of a layer, whatever its kind: its construct without the constant or the operation in it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Shape {
    Is,
    Input,
    Choose { when: Id, then: Id, otherwise: Id },
    Earlier(Id),
    Each(Id),
    Operation,
    Output { call: usize, output: usize },
}

impl<S: Set, K: Kind<S>> Layer<S, K> {
    pub fn shape(&self) -> Shape {
        match self {
            Layer::Is(_) => Shape::Is,
            Layer::Input => Shape::Input,
            Layer::Choose {
                when,
                then,
                otherwise,
            } => Shape::Choose {
                when: when.id(),
                then: then.id(),
                otherwise: otherwise.id(),
            },
            Layer::Earlier { first: _, of } => Shape::Earlier(of.id()),
            Layer::Each(one) => Shape::Each(one.id()),
            Layer::Operation(_) => Shape::Operation,
            Layer::Output { call, output } => Shape::Output {
                call: *call,
                output: *output,
            },
        }
    }

    /// The layer of a table in which each part stands where `to` puts it.
    #[must_use]
    pub fn moved(&self, to: &dyn Fn(Id) -> Id) -> Self {
        match self {
            Layer::Is(value) => Layer::Is(value.clone()),
            Layer::Input => Layer::Input,
            Layer::Choose {
                when,
                then,
                otherwise,
            } => Layer::Choose {
                when: when.moved(to),
                then: then.moved(to),
                otherwise: otherwise.moved(to),
            },
            Layer::Earlier { first, of } => Layer::Earlier {
                first: first.clone(),
                of: of.moved(to),
            },
            Layer::Each(one) => Layer::Each(one.moved(to)),
            Layer::Operation(operation) => Layer::Operation(operation.moved(to)),
            // Its parts are the inputs of the call, which the table has.
            Layer::Output { call, output } => Layer::Output {
                call: *call,
                output: *output,
            },
        }
    }

    /// `if again then first else (first, and then of)` for a delay, in four rows that begin at `row`. Another layer stays.
    pub fn started(self, again: At<bool>, row: usize) -> Vec<S::Layers> {
        match self {
            Layer::Earlier { first, of } => vec![
                K::held(Layer::Is(first.clone())),
                K::held(Layer::Earlier { first, of }),
                <bool as Member<S>>::held(Layer::Each(again)),
                K::held(Layer::Choose {
                    when: At::new(Id(row + 2)),
                    then: At::new(Id(row)),
                    otherwise: At::new(Id(row + 1)),
                }),
            ],
            Layer::Is(_)
            | Layer::Input
            | Layer::Choose { .. }
            | Layer::Each(_)
            | Layer::Operation(_)
            | Layer::Output { .. } => vec![K::held(self)],
        }
    }

    /// All that a layer is.
    fn written(&self) -> (Shape, Option<impl Eq + Hash>, Option<&K::Operation>) {
        let (value, operation) = match self {
            Layer::Is(value) | Layer::Earlier { first: value, .. } => (Some(value.same()), None),
            Layer::Operation(operation) => (None, Some(operation)),
            Layer::Input | Layer::Choose { .. } | Layer::Each(_) | Layer::Output { .. } => {
                (None, None)
            }
        };
        (self.shape(), value, operation)
    }
}

impl<S: Set, K: Kind<S>> PartialEq for Layer<S, K> {
    fn eq(&self, other: &Self) -> bool {
        self.written() == other.written()
    }
}

impl<S: Set, K: Kind<S>> Eq for Layer<S, K> {}

impl<S: Set, K: Kind<S>> Hash for Layer<S, K> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.written().hash(state);
    }
}

/// The first place of a part of `of` places that the place `place` of `places` hears, when a layer and its part have
/// different sizes. Both are rows of as many copies as a call has places, so they fall into runs of one ratio: a place of a
/// sum hears a whole run, and the places of a run of `each` hear one place.
pub fn first_heard(place: usize, places: usize, of: usize) -> usize {
    place * of / places
}

/// The layers that `moved` gives to the function it is given, in that order.
pub fn listed(moved: impl FnOnce(&dyn Fn(Id) -> Id)) -> Vec<Id> {
    let listed = RefCell::default();
    moved(&|id| {
        Vec::push(&mut listed.borrow_mut(), id);
        id
    });
    listed.into_inner()
}
