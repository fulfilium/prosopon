//! The run of a circuit, one tick at a time.

use std::iter;
use std::sync::Arc;

use crate::change::Change;
use crate::circuit::{Circuit, ClockName, Definition, Face, Faces, Table, Values};
use crate::layer::{All, At, Id, Layer};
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
}

impl<S: Set> Here<'_, S> {
    /// The value of a part in this place.
    #[must_use]
    pub fn at<K: Kind<S>>(&self, part: At<K>) -> &K {
        &self.now.row(&part)[self.place]
    }

    /// The values of a part in the run of this place.
    #[must_use]
    pub fn all<K: Kind<S>>(&self, part: &All<K>) -> &[K] {
        &self.now.row(part)[part.runs().run(self.place)]
    }
}

/// A set whose circuits run: each operation [`Does`], and each kind has a default, for a row before the first tick of its
/// clock.
pub trait Runs:
    Set
    + for<'a> Answers<Begin<'a, Self>>
    + for<'a> Answers<Work<'a, Self>>
    + for<'a> Answers<Keep<'a, Self>>
    + for<'a> Answers<Taken<'a, Self>>
{
}

impl<S> Runs for S where
    S: Set
        + for<'a> Answers<Begin<'a, S>>
        + for<'a> Answers<Work<'a, S>>
        + for<'a> Answers<Keep<'a, S>>
        + for<'a> Answers<Taken<'a, S>>
{
}

/// A circuit that runs, with one kept value for each delay and each crossing, and for each of its places.
pub struct Run<S: Set, F: Faces<S>> {
    machine: Machine<S>,
    ports: (F::Into, F::From),
}

/// A table that runs, whose inputs have been put into its values of a tick.
pub(crate) struct Machine<S: Set> {
    /// It has no calls, so each call of a definition keeps its own.
    definition: Arc<Definition<S>>,
    /// The value of each layer at the last tick of its clock.
    pub(crate) now: Store<S>,
    /// What each delay and each crossing gives at its next tick.
    kept: Store<S>,
}

impl<S: Runs> Machine<S> {
    /// `definition` has no calls.
    pub(crate) fn new(definition: Arc<Definition<S>>) -> Self {
        let nodes = &definition.table.nodes;
        let (mut now, mut kept) = (Store::new(nodes.len()), Store::new(nodes.len()));
        for node in nodes {
            let begin = Begin {
                places: node.places,
                now: &mut now,
                kept: &mut kept,
            };
            S::answer(&node.layer, begin);
        }
        Machine {
            definition,
            now,
            kept,
        }
    }

    /// Before its first tick, but each of the delays and crossings in `kept` has what that one of `old` has.
    fn after(definition: Arc<Definition<S>>, old: &Self, kept: &[(Id, Id)]) -> Self {
        let mut machine = Machine::new(definition);
        for &(id, was) in kept {
            let taken = Taken {
                id,
                kept: &mut machine.kept,
                was,
                old: &old.kept,
            };
            S::answer(&machine.definition.layer(id).layer, taken);
        }
        machine
    }

    #[cfg(test)]
    pub(crate) fn definition(&self) -> &Arc<Definition<S>> {
        &self.definition
    }

    /// One tick of the clock `clock`.
    pub(crate) fn tick(&mut self, clock: ClockName) {
        for (id, node) in self
            .definition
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
        for (id, node) in self.definition.layers() {
            let keep = Keep {
                id,
                clock,
                table: &self.definition.table,
                now: &self.now,
                kept: &mut self.kept,
            };
            S::answer(&node.layer, keep);
        }
    }
}

impl<S: Runs, F: Faces<S>> Circuit<S, F> {
    /// The circuit before its first tick.
    #[must_use]
    pub fn start(&self) -> Run<S, F> {
        let Circuit { definition, ports } = self.written_out();
        Run {
            machine: Machine::new(definition),
            ports,
        }
    }
}

impl<S: Runs, F: Faces<S>> Change<S, F> {
    /// The new circuit, going on from a run of the old one: each delay and each crossing that [goes on](Change::kept) has the
    /// value that the old one has, and the others begin.
    ///
    /// ```
    /// use circuits::{On, delay, numbers::Circuit};
    /// struct Sound;
    /// impl clocked::Clock for Sound {}
    ///
    /// let count = |step: f32| {
    ///     Circuit::<On<Sound, (), f32>>::new("count", ((), "count"), |p, ()| {
    ///         p.feedback(delay(0.0_f32), |before| {
    ///             let count = before + step;
    ///             (count, count)
    ///         })
    ///     })
    /// };
    /// let (ones, tens) = (count(1.0), count(10.0));
    /// let [(old, _)] = ones.outputs().collect::<Vec<_>>()[..] else { panic!() };
    /// let [(new, _)] = tens.outputs().collect::<Vec<_>>()[..] else { panic!() };
    /// let mut sound = clocked::Runner::new(Sound);
    /// let mut run = ones.start();
    /// assert_eq!([(); 2].map(|()| run.step(sound.tick(), ())), [1.0, 2.0]);
    /// let mut run = ones.becomes(&tens, [(old, new)]).run(&run);
    /// assert_eq!([(); 2].map(|()| run.step(sound.tick(), ())), [12.0, 22.0]);
    /// ```
    ///
    /// # Panics
    /// When `old` runs another circuit than the old one.
    #[must_use]
    pub fn run(&self, old: &Run<S, F>) -> Run<S, F> {
        assert!(
            old.machine.definition.table.nodes == self.old.written_out().table.nodes,
            "a run of another circuit has other delays"
        );
        let Circuit { definition, ports } = self.new.written_out();
        Run {
            machine: Machine::after(definition, &old.machine, &self.kept()),
            ports,
        }
    }
}

impl<S: Runs, F: Faces<S>> Run<S, F> {
    #[cfg(test)]
    pub(crate) fn now(&self) -> &Store<S> {
        &self.machine.now
    }

    /// One tick of the clock `C`.
    pub fn step<C, P>(&mut self, _: clocked::Tick<C>, input: F::Input) -> F::Output
    where
        C: clocked::Clock,
        F: Face<S, C, P>,
    {
        input.put(F::into(&self.ports.0), &mut self.machine.now);
        self.machine.tick(ClockName::of::<C>());
        F::Output::get(F::from(&self.ports.1), &self.machine.now)
    }
}

/// What a delay or a crossing keeps is what that of another run keeps.
pub struct Taken<'a, S: Set> {
    id: Id,
    kept: &'a mut Store<S>,
    was: Id,
    old: &'a Store<S>,
}

impl<S: Set> Question<S> for Taken<'_, S> {
    type Answer = ();
}

impl<S: Set, K: Kind<S>> Ask<S, K> for Taken<'_, S> {
    fn ask(self, _: &Layer<S, K>) {
        let old = self.old.row(&At::<K>::new(self.was));
        self.kept.row_mut(At::new(self.id)).clone_from_slice(old);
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
            | Layer::Each(..)
            | Layer::Operation(_)
            | Layer::Output { .. } => self.kept.push(iter::empty::<K>()),
        }
    }
}

/// The values of a layer at a tick of its clock, once its parts have theirs.
pub struct Work<'a, S: Set> {
    pub(crate) id: Id,
    pub(crate) places: usize,
    pub(crate) now: &'a mut Store<S>,
    pub(crate) kept: &'a Store<S>,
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
                Layer::Earlier { .. } => self.kept.row(&itself)[place].clone(),
                Layer::Each(one, runs) => self.now.row(one)[runs.owner(place)].clone(),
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
                kept.clone_from_slice(self.now.row(of));
            }
            Layer::Earlier { .. }
            | Layer::Is(_)
            | Layer::Input
            | Layer::Choose { .. }
            | Layer::Each(..)
            | Layer::Operation(_)
            | Layer::Output { .. } => {}
        }
    }
}
