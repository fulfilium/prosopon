//! Which runs a loop goes past, and what it leaves there.

use std::collections::{BTreeMap, BTreeSet};

use super::order::{self, Heard, Loop};
use super::{Before, Begins, Blank, Compiles, Held, Laid, Lane, Taken};
use crate::circuit::Table;
use crate::layer::{Id, Shape};
use crate::run::Work;
use crate::spans::Lengths;
use crate::store::Store;

/// The bytes of layers that have the same value in each place.
pub type Constants = BTreeMap<Id, Vec<u8>>;

/// How a loop goes past a run whose owner has some truth. All that it leaves there is constant then, or nobody hears it.
pub struct Past {
    /// The layer that has the truth of each owner, and the runs.
    pub asks: Id,
    pub runs: Lengths,
    /// The truth of the owner of a run at rest.
    pub rests: bool,
    /// What is constant in a run at rest.
    pub at_rest: Constants,
    /// What the layers have that join places of one such run alone.
    pub joined: Constants,
    /// What is constant in a run that is awake.
    pub awake: Constants,
}

impl Past {
    /// `heard` has each test of a layer, also those that are not worth their cost.
    pub fn new<S: Compiles>(
        table: &Table<S>,
        heard: &BTreeMap<Id, Heard>,
        roots: &BTreeSet<Id>,
        looped: &Loop,
    ) -> Option<Self> {
        let layers: BTreeSet<Id> = order::layers(&looped.steps).into_iter().collect();
        let outside = heard.keys().filter(|id| !layers.contains(id));
        let outside = outside.flat_map(|id| table.parts(*id));
        let left: BTreeSet<Id> = outside.chain(roots.iter().copied()).collect();
        let parts: BTreeSet<Id> = layers.iter().flat_map(|id| table.parts(*id)).collect();
        let asked = parts.into_iter().filter_map(|id| {
            let Shape::Each(asks, runs) = table.node(id).shape() else {
                return None;
            };
            let (lane, _) = S::answer(&table.node(id).layer, Begins);
            (lane == Lane::Truth && order::stops(runs)).then_some((asks, runs))
        });
        let mut asked =
            asked.flat_map(|(asks, runs)| [false, true].map(|rests| (asks, runs, rests)));
        asked.find_map(|(asks, runs, rests)| {
            let at_rest = constants(table, asks, runs, rests);
            let is_heard = |id: &Id| {
                let differs = |(truth, holds): &(Id, bool)| {
                    let constant = at_rest.get(truth);
                    constant.is_some_and(|bytes| bool::of(bytes) != *holds)
                };
                !heard[id].iter().any(differs)
            };
            let joins = order::joins(&looped.steps);
            let is_left = |id: &&Id| joins.contains_key(id) || left.contains(id);
            let leaves: Vec<Id> = layers
                .iter()
                .filter(is_left)
                .copied()
                .filter(is_heard)
                .collect();
            let mut joined = Constants::new();
            for id in &leaves {
                let is_constant = match joins.get(id) {
                    None => at_rest.contains_key(id),
                    Some(joins) => {
                        let ends = |runs| order::ends(runs, looped.places);
                        let (own, resting) = (ends(joins), ends(runs));
                        if own.is_superset(&resting) {
                            let value = of_joined(table, &at_rest, *id);
                            joined.extend(value.map(|value| (*id, value)));
                            joined.contains_key(id)
                        } else {
                            // A zero comes to each lane once, and it changes nothing to add it again.
                            let zero = |part| {
                                at_rest
                                    .get(&part)
                                    .is_some_and(|bytes| bytes.iter().all(|byte| *byte == 0))
                            };
                            table.parts(*id).into_iter().all(zero)
                        }
                    }
                };
                if !is_constant {
                    return None;
                }
            }
            (!leaves.is_empty()).then(|| Past {
                asks,
                runs: runs.clone(),
                rests,
                at_rest,
                joined,
                awake: constants(table, asks, runs, !rests),
            })
        })
    }
}

/// The layers that are constant in a run when the layer `asks` has this truth for its owner.
fn constants<S: Compiles>(table: &Table<S>, asks: Id, runs: &Lengths, truth: bool) -> Constants {
    // The truth of one place is that of each run of each map.
    let everywhere = table.node(asks).places == 1;
    let known = |id: Id| match table.node(id).shape() {
        Shape::Each(one, along) => one == asks && along == runs,
        Shape::Is
        | Shape::Input
        | Shape::Earlier(_)
        | Shape::Choose { .. }
        | Shape::Operation
        | Shape::Output { .. } => everywhere && id == asks,
    };
    let mut constants = Constants::new();
    let mut store = Store::bare(table.nodes.len());
    for (at, node) in table.nodes.iter().enumerate() {
        let id = Id(at);
        let constant = |id: Id| constants.get(&id).cloned();
        let value = match node.shape() {
            _ if known(id) => Some(truth.bytes()),
            Shape::Is => match S::answer(&node.layer, Begins) {
                (_, Before::Constant(bytes)) => Some(bytes),
                (_, Before::First(_) | Before::Nothing) => None,
            },
            Shape::Each(one, along) => {
                let is_everywhere = everywhere
                    || along.are_single()
                    || matches!(table.node(one).shape(), Shape::Is);
                constant(one).filter(|_| is_everywhere)
            }
            Shape::Choose {
                when,
                then,
                otherwise,
            } => constant(when)
                .and_then(|when| constant(if bool::of(&when) { then } else { otherwise })),
            Shape::Operation => {
                let hears = table.hears(id).into_iter();
                let mut hears =
                    hears.map(|(part, runs)| runs.is_none() && constants.contains_key(&part));
                let all = hears.all(|constant| constant);
                all.then(|| worked(table, &mut store, id, 1)).flatten()
            }
            Shape::Input | Shape::Earlier(_) | Shape::Output { .. } => None,
        };
        if let Some(value) = value {
            put(table, &mut store, id, 1, &value);
            constants.insert(id, value);
        }
    }
    constants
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
