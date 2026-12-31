//! What a loop does when it knows truths.
//!
//! A truth of the whole circuit, or of the owner of a run, is one value for many places. A loop asks such a truth once, and
//! has its code written for each of the two answers. In the code for an answer the truth is a constant: a choice on it is one
//! side, what becomes constant is left and not worked out, and what nobody hears then is not worked out either. A loop goes
//! past a run when nothing is left to work out there.

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};

use super::order::{self, Heard, Step};
use super::{Before, Begins, Blank, Compiles, EIGHT, Held, Laid, Lane, Taken, vectors};
use crate::circuit::Table;
use crate::layer::{Id, Shape};
use crate::run::Work;
use crate::spans::Lengths;
use crate::store::Store;

/// The bytes of layers that have the same value in each place that is asked about.
pub type Constants = BTreeMap<Id, Vec<u8>>;

/// Questions that are asked one after the other, each with what comes when its truth is not so and when it is.
pub enum Asks<Q, T> {
    Told(T),
    Ask(Q, Box<[Asks<Q, T>; 2]>),
}

impl<Q, T: Default> Default for Asks<Q, T> {
    fn default() -> Self {
        Asks::Told(T::default())
    }
}

impl<Q, T> Asks<Q, T> {
    /// Each answer at the end of the questions.
    pub fn told(&self) -> Vec<&T> {
        match self {
            Asks::Told(told) => vec![told],
            Asks::Ask(_, next) => next.iter().flat_map(Asks::told).collect(),
        }
    }

    /// Each question.
    pub fn asked(&self) -> Vec<&Q> {
        match self {
            Asks::Told(_) => vec![],
            Asks::Ask(question, next) => std::iter::once(question)
                .chain(next.iter().flat_map(Asks::asked))
                .collect(),
        }
    }
}

/// The truth that the owners of the runs of a map have, one for each run.
pub struct Owner {
    /// The layer that has the truth of each owner.
    pub asks: Id,
    pub runs: Lengths,
}

/// What a loop asks: first the truths of the whole circuit, once, and then those of owners, at each stretch.
pub type Versions = Asks<Id, Whole>;

/// What a loop does when the truths of the whole circuit that it asks have their answers.
#[derive(Default)]
pub struct Whole {
    pub owners: Asks<Owner, Version>,
    /// The sums of one place that have a value without a round.
    pub joined: Constants,
}

/// What a loop does in a stretch when all that it asks has its answer.
#[derive(Default)]
pub struct Version {
    /// From 1 on, and no two versions of a loop have the same.
    pub number: i32,
    /// What is constant, of the layers of the loop and of those that it hears.
    pub constants: Constants,
    /// What is worked out, round by round.
    pub steps: Vec<Step>,
    /// The layers of the loop whose values are constants that somebody hears.
    pub left: Vec<Id>,
    /// The sums of runs that have a value without a round.
    pub joined: Constants,
}

/// A truth that may be asked.
#[derive(Clone, PartialEq)]
enum Truth {
    Whole(Id),
    Owner(Id, Lengths),
}

/// The truths that have answers, each with its answer.
type Known = Vec<(Truth, bool)>;

/// How many truths a loop asks on the way to one version, so that it has at most eight versions.
const MOST_ASKED: usize = 3;

/// How many vectors an answer must save, of those that are worked out for eight places, so that a truth is asked, unless it
/// saves them all. The loop has its code twice for it.
const WORTH_ASKING: usize = 8;

/// What a loop knows about itself that each version is made from.
struct Loops<'a, S: Compiles> {
    table: &'a Table<S>,
    /// Each test of a layer, also those that are not worth their cost.
    heard: &'a BTreeMap<Id, Heard>,
    steps: &'a [Step],
    places: usize,
    layers: BTreeSet<Id>,
    /// The layers that something outside the loop hears.
    outside: BTreeSet<Id>,
    numbers: Cell<i32>,
}

/// The versions of a loop with these steps.
pub fn versions<S: Compiles>(
    table: &Table<S>,
    heard: &BTreeMap<Id, Heard>,
    roots: &BTreeSet<Id>,
    steps: &[Step],
    places: usize,
) -> Versions {
    let layers: BTreeSet<Id> = order::layers(steps).into_iter().collect();
    let outside = heard.keys().filter(|id| !layers.contains(id));
    let outside = outside.flat_map(|id| table.parts(*id));
    let outside = outside.chain(roots.iter().copied()).collect();
    let loops = Loops {
        table,
        heard,
        steps,
        places,
        layers,
        outside,
        numbers: Cell::new(0),
    };
    let (mut whole, mut owners) = (vec![], vec![]);
    for id in &loops.layers {
        if let Shape::Choose { when, .. } = table.node(*id).shape() {
            let truth = order::source(table, when);
            let node = table.node(truth);
            let is_new = !whole.contains(&Truth::Whole(truth));
            let is_asked = node.places == 1
                && !matches!(node.shape(), Shape::Is)
                && !loops.layers.contains(&truth);
            if is_asked && is_new {
                whole.push(Truth::Whole(truth));
            }
        }
        for part in table.parts(*id) {
            let Shape::Each(asks, runs) = table.node(part).shape() else {
                continue;
            };
            let (lane, _) = S::answer(&table.node(part).layer, Begins);
            let truth = Truth::Owner(asks, runs.clone());
            let is_asked =
                lane == Lane::Truth && table.node(asks).places != 1 && order::stops(runs);
            if is_asked && !owners.contains(&truth) {
                owners.push(truth);
            }
        }
    }
    loops.ask(
        &whole,
        &mut vec![],
        &|truth| match truth {
            Truth::Whole(id) => Some(*id),
            Truth::Owner(..) => None,
        },
        &|known| {
            let version = loops.version(known);
            let owners = loops.ask(
                &owners,
                known,
                &|truth| match truth {
                    Truth::Owner(asks, runs) => Some(Owner {
                        asks: *asks,
                        runs: runs.clone(),
                    }),
                    Truth::Whole(_) => None,
                },
                &|known| loops.version(known),
            );
            let joined = version.joined.into_iter();
            let joined = joined.filter(|(id, _)| table.node(*id).places == 1);
            Whole {
                owners,
                joined: joined.collect(),
            }
        },
    )
}

impl<S: Compiles> Loops<'_, S> {
    /// Asks those of `truths` that save enough, the one that saves most first.
    fn ask<Q, T>(
        &self,
        truths: &[Truth],
        known: &mut Known,
        question: &dyn Fn(&Truth) -> Option<Q>,
        told: &dyn Fn(&mut Known) -> T,
    ) -> Asks<Q, T> {
        let best = (known.len() < MOST_ASKED)
            .then(|| {
                let here = self.work(&self.version(known));
                let unasked: Vec<&Truth> = truths
                    .iter()
                    .filter(|truth| known.iter().all(|(known, _)| known != *truth))
                    .collect();
                let saving = unasked.into_iter().filter_map(|truth| {
                    let answers = [false, true].map(|so| {
                        known.push((truth.clone(), so));
                        let work = self.work(&self.version(known));
                        known.pop();
                        work
                    });
                    let saved = answers.map(|work| here.saturating_sub(work));
                    let goes_past = (0..2).any(|answer| answers[answer] == 0 && saved[answer] > 0);
                    let is_worth = goes_past || saved.iter().any(|saved| *saved >= WORTH_ASKING);
                    is_worth.then(|| (saved[0] + saved[1], truth))
                });
                // The first of those that save most.
                saving.reduce(|best, next| if next.0 > best.0 { next } else { best })
            })
            .flatten();
        let Some((asked, truth)) = best.and_then(|(_, truth)| Some((question(truth)?, truth)))
        else {
            return Asks::Told(told(known));
        };
        let next = [false, true].map(|so| {
            known.push((truth.clone(), so));
            let next = self.ask(truths, known, question, told);
            known.pop();
            next
        });
        Asks::Ask(asked, Box::new(next))
    }

    /// How many vectors have instructions in a round.
    fn work(&self, version: &Version) -> usize {
        let layers = order::layers(&version.steps).into_iter();
        let work = layers.filter(|id| match self.table.node(*id).shape() {
            Shape::Choose { when, .. } => !version.constants.contains_key(&when),
            Shape::Is | Shape::Input | Shape::Earlier(_) | Shape::Output { .. } => false,
            Shape::Each(..) | Shape::Operation => true,
        });
        work.map(|id| {
            let (lane, _) = S::answer(&self.table.node(id).layer, Begins);
            vectors(lane, EIGHT)
        })
        .sum()
    }

    fn version(&self, known: &[(Truth, bool)]) -> Version {
        let table = self.table;
        let (constants, everywhere) = if known.is_empty() {
            (Constants::new(), BTreeSet::new())
        } else {
            constants(table, known)
        };
        let is_heard = |id: &Id| {
            let differs = |(truth, holds): &(Id, bool)| {
                let constant = constants.get(truth);
                constant.is_some_and(|bytes| bool::of(bytes) != *holds)
            };
            !self.heard[id].iter().any(differs)
        };
        let joins = order::joins(self.steps);
        let mut joined = Constants::new();
        if !known.is_empty() {
            for (id, runs) in &joins {
                let own = order::ends(runs, self.places);
                let parts_everywhere = table
                    .parts(*id)
                    .iter()
                    .all(|part| everywhere.contains(part));
                // All stretches of a run of the sum have the same value of what it joins: each owner that was asked has the
                // whole run, or it is the same everywhere. A sum of one place ends after the loop, where only the truths of
                // the whole circuit are known.
                let is_one = if table.node(*id).places == 1 {
                    let whole = |(truth, _): &(Truth, bool)| matches!(truth, Truth::Whole(_));
                    parts_everywhere && known.iter().any(whole)
                } else {
                    parts_everywhere
                        || known.iter().all(|(truth, _)| match truth {
                            Truth::Whole(_) => true,
                            Truth::Owner(_, asked) => {
                                own.is_superset(&order::ends(asked, self.places))
                            }
                        })
                };
                if is_one {
                    let value = of_joined(table, &constants, *id);
                    joined.extend(value.map(|value| (*id, value)));
                }
            }
        }
        let is_left = |id: &&Id| joins.contains_key(id) || self.outside.contains(id);
        let roots = self.layers.iter().filter(is_left).filter(|id| is_heard(id));
        let mut next: Vec<Id> = roots.copied().collect();
        let mut needed = BTreeSet::new();
        while let Some(id) = next.pop() {
            if !self.layers.contains(&id) || !needed.insert(id) {
                continue;
            }
            if constants.contains_key(&id) || joined.contains_key(&id) {
                continue;
            }
            next.extend(self.heard[&id].iter().map(|(truth, _)| *truth));
            match table.node(id).shape() {
                Shape::Choose {
                    when,
                    then,
                    otherwise,
                } => match constants.get(&when) {
                    Some(when) => next.push(if bool::of(when) { then } else { otherwise }),
                    None => next.extend([when, then, otherwise]),
                },
                Shape::Is
                | Shape::Input
                | Shape::Earlier(_)
                | Shape::Each(..)
                | Shape::Operation
                | Shape::Output { .. } => next.extend(table.parts(id)),
            }
        }
        let is_worked_out = |id: &Id| {
            needed.contains(id) && !constants.contains_key(id) && !joined.contains_key(id)
        };
        let steps = worked_out(self.steps, &constants, &is_worked_out);
        let left = needed.iter().copied();
        let left = left.filter(|id| constants.contains_key(id)).collect();
        self.numbers.set(self.numbers.get() + 1);
        Version {
            number: self.numbers.get(),
            constants,
            steps,
            left,
            joined,
        }
    }
}

/// The steps with these layers alone, and without the tests whose truths are constant.
fn worked_out(steps: &[Step], constants: &Constants, is: &dyn Fn(&Id) -> bool) -> Vec<Step> {
    let kept = steps.iter().flat_map(|step| match step {
        Step::Layer(id) => Vec::from_iter(is(id).then_some(Step::Layer(*id))),
        Step::Joins(id, runs) => Vec::from_iter(is(id).then(|| Step::Joins(*id, runs.clone()))),
        Step::When(truth, holds, steps) => {
            let inside = worked_out(steps, constants, is);
            match constants.get(truth) {
                Some(bytes) if bool::of(bytes) == *holds => inside,
                Some(_) => vec![],
                None if inside.is_empty() => vec![],
                None => vec![Step::When(*truth, *holds, inside)],
            }
        }
        Step::Loop(_) => unreachable!("a loop has no loop inside"),
    });
    kept.collect()
}

/// The layers that are constant when these truths have these answers, and which of them are the same in each place of any
/// run, not only in the places of the owners that were asked about.
fn constants<S: Compiles>(table: &Table<S>, known: &[(Truth, bool)]) -> (Constants, BTreeSet<Id>) {
    let answer = |truth: &Truth| known.iter().find(|(known, _)| known == truth);
    let mut constants = Constants::new();
    let mut everywhere = BTreeSet::new();
    let mut store = Store::bare(table.nodes.len());
    for (at, node) in table.nodes.iter().enumerate() {
        let id = Id(at);
        let constant = |id: Id| constants.get(&id).cloned();
        let (value, is_everywhere) = if let Some((_, so)) = answer(&Truth::Whole(id)) {
            (Some(so.bytes()), true)
        } else {
            match node.shape() {
                Shape::Is => match S::answer(&node.layer, Begins) {
                    (_, Before::Constant(bytes)) => (Some(bytes), true),
                    (_, Before::First(_) | Before::Nothing) => (None, false),
                },
                Shape::Each(one, along) => {
                    if let Some((_, so)) = answer(&Truth::Owner(one, along.clone())) {
                        (Some(so.bytes()), false)
                    } else {
                        let same = everywhere.contains(&one);
                        let each = same || along.are_single() || order::spread(table, id);
                        (constant(one).filter(|_| each), same)
                    }
                }
                Shape::Choose {
                    when,
                    then,
                    otherwise,
                } => {
                    let side =
                        constant(when).map(|when| if bool::of(&when) { then } else { otherwise });
                    let same = side.is_some_and(|side| {
                        everywhere.contains(&when) && everywhere.contains(&side)
                    });
                    (side.and_then(constant), same)
                }
                Shape::Operation => {
                    let hears = table.hears(id);
                    let all = hears
                        .iter()
                        .all(|(part, runs)| runs.is_none() && constants.contains_key(part));
                    let same = hears.iter().all(|(part, _)| everywhere.contains(part));
                    (
                        all.then(|| worked(table, &mut store, id, 1)).flatten(),
                        same,
                    )
                }
                Shape::Input | Shape::Earlier(_) | Shape::Output { .. } => (None, false),
            }
        };
        if let Some(value) = value {
            put(table, &mut store, id, 1, &value);
            constants.insert(id, value);
            if is_everywhere {
                everywhere.insert(id);
            }
        }
    }
    (constants, everywhere)
}

/// What a layer that joins constants has for each of its runs, when it is the same.
fn of_joined<S: Compiles>(table: &Table<S>, constants: &Constants, id: Id) -> Option<Vec<u8>> {
    let mut store = Store::bare(table.nodes.len());
    for part in table.parts(id) {
        put(
            table,
            &mut store,
            part,
            table.node(part).places,
            constants.get(&part)?,
        );
    }
    worked(table, &mut store, id, table.node(id).places)
}

/// Gives a layer this value in so many places.
fn put<S: Compiles>(table: &Table<S>, store: &mut Store<S>, id: Id, places: usize, value: &[u8]) {
    let taken = Taken {
        store,
        id,
        places,
        tick: &value.repeat(places),
    };
    S::answer(&table.node(id).layer, taken);
}

/// What the run gives an operation in so many places, when it is the same in each.
fn worked<S: Compiles>(
    table: &Table<S>,
    store: &mut Store<S>,
    id: Id,
    places: usize,
) -> Option<Vec<u8>> {
    let layer = &table.node(id).layer;
    S::answer(layer, Blank { store, id, places });
    let work = Work {
        id,
        places,
        now: store,
        // A delay is no operation.
        kept: &Store::bare(0),
    };
    S::answer(layer, work);
    let (lane, _) = S::answer(layer, Begins);
    let mut bytes = vec![0; places * lane.size()];
    let laid = Laid {
        store,
        id,
        tick: &mut bytes,
    };
    S::answer(layer, laid);
    let mut values = bytes.chunks(lane.size());
    let first = values.next()?;
    values.all(|value| value == first).then(|| first.to_vec())
}
