//! The run of a circuit, one tick at a time.

use std::iter;

use crate::circuit::{Circuit, ClockName, Face, Faces, Table, Values};
use crate::layer::{All, At, Id, Layer, first_heard};
use crate::set::{Answers, Ask, Kind, Question, Set};
use crate::store::Store;

/// What the run asks of an operation: the `K` that it gives.
pub trait Does<S: Set, K> {
    fn run(&self, here: &Here<'_, S>) -> K;
}

/// The values of a tick, for an operation in one place.
pub struct Here<'a, S: Set> {
    now: &'a Store<S>,
    place: usize,
    /// How many places the operation has.
    places: usize,
}

impl<S: Set> Here<'_, S> {
    /// The value of a part in this place.
    #[must_use]
    pub fn at<K: Kind<S>>(&self, part: At<K>) -> &K {
        &self.now.row(part)[self.place]
    }

    /// The values of a part in all its places. When the operation is in a definition that is used at many places, they are
    /// those of its own copy.
    #[must_use]
    pub fn all<K: Kind<S>>(&self, part: All<K>) -> &[K] {
        let row = self.now.row(part);
        let first = first_heard(self.place, self.places, row.len());
        &row[first..][..row.len() / self.places]
    }
}

/// A set whose circuits run: each operation [`Does`], and each kind has a default, for a row before the first tick of its
/// clock.
pub trait Runs:
    Set
    + for<'a> Answers<Begin<'a, Self>>
    + for<'a> Answers<Work<'a, Self>>
    + for<'a> Answers<Keep<'a, Self>>
{
}

impl<S> Runs for S where
    S: Set
        + for<'a> Answers<Begin<'a, S>>
        + for<'a> Answers<Work<'a, S>>
        + for<'a> Answers<Keep<'a, S>>
{
}

/// A circuit that runs, with one kept value for each delay and each crossing, and for each of its places.
pub struct Run<S: Set, F: Faces<S>> {
    /// It has no calls, so each call of a definition keeps its own.
    circuit: Circuit<S, F>,
    /// The value of each layer at the last tick of its clock.
    now: Store<S>,
    /// What each delay and each crossing gives at its next tick.
    kept: Store<S>,
}

impl<S: Runs, F: Faces<S>> Circuit<S, F> {
    /// The circuit before its first tick.
    #[must_use]
    pub fn start(&self) -> Run<S, F> {
        let circuit = self.written_out();
        let nodes = &circuit.definition.table.nodes;
        let (mut now, mut kept) = (Store::new(nodes.len()), Store::new(nodes.len()));
        for node in nodes {
            let begin = Begin {
                places: node.places,
                now: &mut now,
                kept: &mut kept,
            };
            S::answer(&node.layer, begin);
        }
        Run { circuit, now, kept }
    }
}

impl<S: Runs, F: Faces<S>> Run<S, F> {
    #[cfg(test)]
    pub(crate) fn now(&self) -> &Store<S> {
        &self.now
    }

    /// One tick of the clock `C`.
    pub fn step<C, P>(&mut self, _: clocked::Tick<C>, input: F::Input) -> F::Output
    where
        C: clocked::Clock,
        F: Face<S, C, P>,
    {
        let clock = ClockName::of::<C>();
        input.put(F::into(&self.circuit.ports.0), &mut self.now);
        for (id, node) in self
            .circuit
            .layers()
            .filter(|(_, node)| node.clock == clock)
        {
            let work = Work {
                id,
                places: node.places,
                now: &mut self.now,
                kept: &self.kept,
            };
            S::answer(&node.layer, work);
        }
        // All of `now` is worked out, so what one of these takes never depends on another.
        for (id, node) in self.circuit.layers() {
            let keep = Keep {
                id,
                clock,
                table: &self.circuit.definition.table,
                now: &self.now,
                kept: &mut self.kept,
            };
            S::answer(&node.layer, keep);
        }
        F::Output::get(F::from(&self.circuit.ports.1), &self.now)
    }
}

/// The rows of a layer before the first tick.
pub struct Begin<'a, S: Set> {
    places: usize,
    now: &'a mut Store<S>,
    kept: &'a mut Store<S>,
}

impl<S: Set> Question<S> for Begin<'_, S> {
    type Answer = ();
}

impl<S: Set, K: Kind<S> + Default> Ask<S, K> for Begin<'_, S> {
    fn ask(self, layer: &Layer<S, K>) {
        self.now.push(iter::repeat_n(K::default(), self.places));
        match layer {
            Layer::Earlier { first, of: _ } => {
                self.kept.push(iter::repeat_n(first.clone(), self.places));
            }
            Layer::Is(_)
            | Layer::Input
            | Layer::Choose { .. }
            | Layer::Each(_)
            | Layer::Operation(_)
            | Layer::Output { .. } => self.kept.push(iter::empty::<K>()),
        }
    }
}

/// The values of a layer at a tick of its clock, once its parts have theirs.
pub struct Work<'a, S: Set> {
    id: Id,
    places: usize,
    now: &'a mut Store<S>,
    kept: &'a Store<S>,
}

impl<S: Set> Question<S> for Work<'_, S> {
    type Answer = ();
}

impl<S: Set, K: Kind<S>> Ask<S, K> for Work<'_, S>
where
    K::Operation: Does<S, K>,
{
    fn ask(self, layer: &Layer<S, K>) {
        let itself = At::<K>::new(self.id);
        for place in 0..self.places {
            let here = Here {
                now: self.now,
                place,
                places: self.places,
            };
            let value = match layer {
                Layer::Is(value) => value.clone(),
                Layer::Input | Layer::Output { .. } => here.at(itself).clone(),
                Layer::Choose {
                    when,
                    then,
                    otherwise,
                } => here
                    .at(if *here.at(*when) { *then } else { *otherwise })
                    .clone(),
                Layer::Earlier { .. } => self.kept.row(itself)[place].clone(),
                Layer::Each(one) => {
                    let row = self.now.row(*one);
                    row[first_heard(place, self.places, row.len())].clone()
                }
                Layer::Operation(operation) => operation.run(&here),
            };
            self.now.row_mut(itself)[place] = value;
        }
    }
}

/// A delay or a crossing takes the value of its part, when this was a tick of the clock of the part.
pub struct Keep<'a, S: Set> {
    id: Id,
    clock: ClockName,
    table: &'a Table<S>,
    now: &'a Store<S>,
    kept: &'a mut Store<S>,
}

impl<S: Set> Question<S> for Keep<'_, S> {
    type Answer = ();
}

impl<S: Set, K: Kind<S>> Ask<S, K> for Keep<'_, S> {
    fn ask(self, layer: &Layer<S, K>) {
        match layer {
            Layer::Earlier { first: _, of } if self.table.node(of.id()).clock == self.clock => {
                let kept = self.kept.row_mut(At::new(self.id));
                kept.clone_from_slice(self.now.row(*of));
            }
            Layer::Earlier { .. }
            | Layer::Is(_)
            | Layer::Input
            | Layer::Choose { .. }
            | Layer::Each(_)
            | Layer::Operation(_)
            | Layer::Output { .. } => {}
        }
    }
}
