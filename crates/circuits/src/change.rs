//! A circuit that takes the place of another while it runs: which signals of the two are one, and so what the new one keeps.

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::mem::discriminant;

use crate::circuit::{Circuit, Definition, Faces, Node};
use crate::layer::{Id, Shape};
use crate::readings::classes;
use crate::rewrite::Went;
use crate::set::Set;

/// A circuit that takes the place of another between two ticks. Some signals of the old one have another equation in the new
/// one. Each of these is one signal: the old equation gave it up to the change, and the new one gives it from there on. So a
/// delay that hears it has, at the first tick of the new circuit, what the old equation gave.
///
/// [`run`](Change::run) makes the change in a run, and [`rows`](Change::rows) says how to make it in a compiled module.
pub struct Change<S: Set, F: Faces<S>> {
    pub(crate) old: Circuit<S, F>,
    pub(crate) new: Circuit<S, F>,
    pub(crate) signals: Vec<Renewed>,
}

/// A signal with another equation: the numbers of the calls on the way to a definition, and its layer there in the old
/// circuit and in the new one.
pub(crate) struct Renewed {
    pub(crate) calls: Vec<usize>,
    pub(crate) old: Id,
    pub(crate) new: Id,
}

impl<S: Set, F: Faces<S>> Circuit<S, F> {
    /// The change from this circuit to `new`. `signals` are those that have another equation there: a layer of `new`, and the
    /// layer of this circuit that was this signal until then. What neither hears them nor is changed need not be said, nor
    /// need what hears them: [`same`](Circuit::same) finds it. What has another equation and is not said begins as a new
    /// signal does, with what hears it.
    ///
    /// A layer of `new` is one signal for all that hears it. So where the new equation of a signal is an input or another
    /// signal alone, call a definition that gives its input: the output of that call is a layer of its own.
    ///
    /// Two delays that are written alike can have two values after an earlier change. When `new` has only one of them, say
    /// which it is, as one of the `signals`.
    ///
    /// For a signal inside a definition, make the change of the definition, and [`replace`](Circuit::replace) makes it in
    /// each call.
    #[must_use]
    pub fn becomes(&self, new: &Self, signals: BTreeMap<Id, Id>) -> Change<S, F> {
        Change {
            old: self.clone(),
            new: new.clone(),
            signals: signals
                .into_iter()
                .map(|(new, old)| Renewed {
                    calls: vec![],
                    old,
                    new,
                })
                .collect(),
        }
    }
}

/// A circuit written out, in which each input and each output of a call still is a layer of its own. So two outputs are two
/// signals, also when a definition gives one layer for both, or one of its inputs, and an input is another signal than what
/// the caller puts in.
struct Seamed<S: Set> {
    nodes: Vec<Node<S>>,
    went: Went,
    /// Each input and each output of a call, with the layer that gives it.
    seams: BTreeMap<Id, Id>,
}

impl<S: Set> Seamed<S> {
    fn of(definition: &Definition<S>) -> Self {
        let mut seams = BTreeMap::new();
        let (written, went) = definition.written_with(&mut |table, node, layer| {
            let seam = Id(table.nodes.len());
            table.nodes.push(node);
            seams.insert(seam, layer);
            seam
        });
        Seamed {
            nodes: written.table.nodes,
            went,
            seams,
        }
    }

    /// Where a layer went that is at the end of these calls.
    fn find(&self, calls: &[usize], layer: Id) -> Id {
        let went = calls
            .iter()
            .fold(&self.went, |went, call| &went.calls[*call]);
        went.layers[layer.0]
    }

    /// The layer of the definition that gives this output of a call, and any other layer itself. What goes into an input is a
    /// signal of the caller, so an input stays one.
    fn inside(&self, layer: Id) -> Id {
        match self.nodes[layer.0].shape() {
            Shape::Output { .. } => self.inside(self.seams[&layer]),
            Shape::Input
            | Shape::Is
            | Shape::Choose { .. }
            | Shape::Earlier(_)
            | Shape::Each(..)
            | Shape::Operation => layer,
        }
    }

    /// The delays and crossings, each with its layer in the circuit [written out](Circuit::written_out).
    fn cuts(&self) -> impl Iterator<Item = (Id, Id)> {
        let nodes = self.nodes.iter().enumerate();
        let written = nodes.filter(|(at, _)| !self.seams.contains_key(&Id(*at)));
        let written = written.enumerate();
        written
            .filter(|(_, (_, node))| node.is_cut())
            .map(|(written, (at, _))| (Id(at), Id(written)))
    }
}

/// Whether a value that one keeps can be kept by the other.
fn alike<S: Set>(old: &Node<S>, new: &Node<S>) -> bool {
    old.is_cut()
        && new.is_cut()
        && discriminant(&old.layer) == discriminant(&new.layer)
        && (old.clock, old.places) == (new.clock, new.places)
}

impl<S: Set, F: Faces<S>> Change<S, F> {
    /// The circuit that takes the place of the other.
    #[must_use]
    pub fn circuit(self) -> Circuit<S, F> {
        self.new
    }

    /// Each delay and each crossing of the new circuit that goes on with the value of one of the old circuit, and that one:
    /// layers of the two circuits [written out](Circuit::written_out). The others begin at their first value.
    ///
    /// A delay that has another equation itself goes on with its own value. Another goes on with that of the delay that is
    /// the [same](Circuit::same), when what hears a signal with another equation is taken to hear the old signal. Where
    /// several are the same, the first goes on as the first: an earlier change can have left two values to two that are
    /// written alike. A delay that is the same as none goes on as the output of a call that it gives.
    pub(crate) fn kept(&self) -> Vec<(Id, Id)> {
        let (old, new) = (Seamed::of(&self.old), Seamed::of(&self.new));
        let signals: BTreeMap<Id, Id> = self
            .signals
            .iter()
            .map(|signal| {
                let (calls, was, is) = (&signal.calls, signal.old, signal.new);
                (new.find(calls, is), old.find(calls, was))
            })
            .collect();

        // The layers of `new` come after those of `old`. What a layer hears in place of each, which stands no later.
        let olds = old.nodes.len();
        let mut heard: Vec<Id> = vec![];
        for at in (0..olds).map(Id) {
            heard.push(old.seams.get(&at).map_or(at, |given| heard[given.0]));
        }
        for at in (0..new.nodes.len()).map(Id) {
            heard.push(match (signals.get(&at), new.seams.get(&at)) {
                (Some(was), _) => heard[was.0],
                (None, Some(given)) => heard[olds + given.0],
                (None, None) => Id(olds + at.0),
            });
        }
        let classes = classes(&old.nodes, &new.nodes, |part| heard[part.0]);

        let delays: BTreeSet<Id> = old.cuts().map(|(at, _)| classes[at.0]).collect();
        // Of several signals that one delay gives, its own comes first in the table, and so last here.
        let itself: BTreeMap<Id, Id> = signals
            .iter()
            .rev()
            .map(|(is, was)| (*is, new.inside(*is), heard[was.0]))
            .filter(|(is, gives, _)| is == gives || !delays.contains(&classes[olds + gives.0]))
            .map(|(_, gives, was)| (gives, was))
            .filter(|(gives, was)| alike(&old.nodes[was.0], &new.nodes[gives.0]))
            .collect();
        // A delay of the new circuit may be written as one that goes on with another equation. It comes after the others.
        let gone_on: BTreeSet<&Id> = itself.values().collect();
        let (gone_on, free): (Vec<_>, Vec<_>) =
            old.cuts().partition(|(at, _)| gone_on.contains(at));
        let mut same: HashMap<Id, VecDeque<Id>> = HashMap::new();
        for (at, written) in free.into_iter().chain(gone_on) {
            same.entry(classes[at.0]).or_default().push_back(written);
        }
        let written: BTreeMap<Id, Id> = old.cuts().collect();
        let of = |(at, is): (Id, Id)| {
            if let Some(was) = itself.get(&at) {
                return Some((is, written[was]));
            }
            let same = same.get_mut(&classes[olds + at.0])?;
            let was = *same.front()?;
            // The last one serves all that are left.
            if same.len() > 1 {
                same.pop_front();
            }
            Some((is, was))
        };
        new.cuts().filter_map(of).collect()
    }
}
