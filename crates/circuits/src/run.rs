//! The run of a circuit, one tick at a time.

use clocked::Tick;

use crate::circuit::{Circuit, ClockName, Face, Faces, Node, Values};
use crate::layer::{
    At, Comparison, Kept, Kind, Layer, Narrow, Number, Numeric, Operation, Term, Truth, Wide,
};
use crate::numbers::{exponent, scale};
use crate::store::Store;

/// A circuit that runs, with one kept number for each delay and each crossing, and for each of its places.
pub struct Run<'a, F: Faces> {
    circuit: &'a Circuit<F>,
    /// The value of each layer at the last tick of its clock.
    now: Store,
    /// What each delay and each crossing gives at its next tick.
    kept: Store,
}

impl<F: Faces> Circuit<F> {
    /// The circuit before its first tick.
    #[must_use]
    pub fn start(&self) -> Run<'_, F> {
        fn first<K: Kind>(kept: &mut Store, at: At<K>, places: usize, value: K) {
            for place in 0..places {
                kept.set(at, place, value);
            }
        }
        let nodes = &self.table.nodes;
        let mut kept = Store::new(nodes, |node| node.layer.kept().is_some());
        for (id, node) in self.layers() {
            match node.layer.kept() {
                Some(Kept::Narrow(cut)) => first(&mut kept, At::new(id), node.places, cut.first),
                Some(Kept::Wide(cut)) => first(&mut kept, At::new(id), node.places, cut.first),
                Some(Kept::Truth(cut)) => first(&mut kept, At::new(id), node.places, cut.first),
                None => {}
            }
        }
        Run {
            circuit: self,
            now: Store::new(nodes, |_| true),
            kept,
        }
    }
}

impl<F: Faces> Run<'_, F> {
    #[cfg(test)]
    pub(crate) fn now(&self) -> &Store {
        &self.now
    }

    /// One tick of the clock `C`.
    pub fn step<C, P>(&mut self, _: Tick<C>, input: F::Input) -> F::Output
    where
        C: clocked::Clock,
        F: Face<C, P>,
    {
        let clock = ClockName::of::<C>();
        let nodes = &self.circuit.table.nodes;
        input.put(F::into(&self.circuit.ports.0), &mut self.now);
        for (id, node) in self
            .circuit
            .layers()
            .filter(|(_, node)| node.clock == clock)
        {
            for place in 0..node.places {
                match node.layer {
                    Layer::Narrow(narrow) => {
                        let value = match narrow {
                            Narrow::Number(number) => self.number(At::new(id), number, place),
                            #[allow(
                                clippy::cast_possible_truncation,
                                reason = "`narrow` is the nearest `f32`"
                            )]
                            Narrow::OfWide(x) => self.now.get(x, place) as f32,
                        };
                        self.now.set(At::new(id), place, value);
                    }
                    Layer::Wide(wide) => {
                        let value = match wide {
                            Wide::Number(number) => self.number(At::new(id), number, place),
                            Wide::OfNarrow(x) => f64::from(self.now.get(x, place)),
                            Wide::Floor(x) => self.now.get(x, place).floor(),
                            Wide::Exponent(x) => exponent(self.now.get(x, place)),
                            Wide::Scale(x, n) => {
                                scale(self.now.get(x, place), self.now.get(n, place))
                            }
                        };
                        self.now.set(At::new(id), place, value);
                    }
                    Layer::Truth(truth) => {
                        let value = match truth {
                            Truth::Term(term) => self.term(At::new(id), term, place),
                            Truth::Narrow(comparison, x, y) => {
                                self.compared(comparison, x, y, place)
                            }
                            Truth::Wide(comparison, x, y) => self.compared(comparison, x, y, place),
                        };
                        self.now.set(At::new(id), place, value);
                    }
                }
            }
        }
        // All of `now` is worked out, so what one of these takes never depends on another.
        for (id, node) in self.circuit.layers() {
            match node.layer.kept() {
                Some(Kept::Narrow(cut)) => {
                    keep(&mut self.kept, &self.now, nodes, clock, At::new(id), cut.of);
                }
                Some(Kept::Wide(cut)) => {
                    keep(&mut self.kept, &self.now, nodes, clock, At::new(id), cut.of);
                }
                Some(Kept::Truth(cut)) => {
                    keep(&mut self.kept, &self.now, nodes, clock, At::new(id), cut.of);
                }
                None => {}
            }
        }
        F::Output::get(F::from(&self.circuit.ports.1), &self.now)
    }

    fn term<K: Kind>(&self, itself: At<K>, term: Term<K, At<K>, At<bool>>, place: usize) -> K {
        match term {
            Term::Is(value) => value,
            Term::Input => self.now.get(itself, place),
            Term::Choose {
                when,
                then,
                otherwise,
            } => self.now.get(
                if self.now.get(when, place) {
                    then
                } else {
                    otherwise
                },
                place,
            ),
            Term::Earlier { .. } => self.kept.get(itself, place),
            Term::Each(one) => self.now.get(one, 0),
        }
    }

    fn number<K: Numeric>(
        &self,
        itself: At<K>,
        number: Number<K, At<K>, At<bool>>,
        place: usize,
    ) -> K {
        let at = |x: At<K>| self.now.get(x, place);
        match number {
            Number::Term(term) => self.term(itself, term, place),
            Number::Operation(Operation::Add, x, y) => at(x) + at(y),
            Number::Operation(Operation::Subtract, x, y) => at(x) - at(y),
            Number::Operation(Operation::Multiply, x, y) => at(x) * at(y),
            Number::Operation(Operation::Divide, x, y) => at(x) / at(y),
            Number::Root(x) => at(x).root(),
            Number::Sum(x) => {
                let places = self.circuit.table.nodes[x.id().0].places;
                let mut lanes = [K::NOTHING; 8];
                for place in 0..places {
                    lanes[place % 8] = lanes[place % 8] + self.now.get(x, place);
                }
                lanes.into_iter().fold(K::NOTHING, |sum, lane| sum + lane)
            }
        }
    }

    fn compared<K: Numeric>(
        &self,
        comparison: Comparison,
        x: At<K>,
        y: At<K>,
        place: usize,
    ) -> bool {
        let (x, y) = (self.now.get(x, place), self.now.get(y, place));
        match comparison {
            Comparison::Below => x < y,
            Comparison::Above => x > y,
        }
    }
}

/// The delay or crossing at `at` takes the value of `of`, when this was a tick of the clock of `of`.
fn keep<K: Kind>(
    kept: &mut Store,
    now: &Store,
    nodes: &[Node],
    clock: ClockName,
    at: At<K>,
    of: At<K>,
) {
    let Node {
        clock: from,
        places,
        ..
    } = nodes[of.id().0];
    if from == clock {
        for place in 0..places {
            kept.set(at, place, now.get(of, place));
        }
    }
}
