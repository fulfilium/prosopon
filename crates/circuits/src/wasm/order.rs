//! In which order the layers of a tick are worked out, and inside which tests.

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};
use std::iter;

use super::bytes::EIGHT;
use super::versions::{self, Versions};
use super::{Begins, Compiles};
use crate::circuit::{ClockName, Definition, Table};
use crate::layer::{Id, Shape};
use crate::set::Set;
use crate::spans::Lengths;

/// A step of a tick, or of a round of a loop.
pub enum Step {
    /// These are taken when some place of the row, or of the eight that the loop is at, has this truth.
    When(Id, bool, Vec<Step>),
    Layer(Id),
    /// The layer joins these runs of the places that the loop goes over. It takes the eight of this round, and has the value of a
    /// run when the loop is at its end.
    Joins(Id, Lengths),
    Loop(Loop),
}

/// These steps, for eight of so many places and then for the next eight. Each layer in them has so many places or joins them.
pub struct Loop {
    pub places: usize,
    pub steps: Vec<Step>,
    pub versions: Versions,
}

/// How a tick of one clock is worked out.
pub struct Order {
    pub steps: Vec<Step>,
    /// The layers that have no row, because each loop that hears one reads the value of the owner when it comes to a run: each
    /// with the layer that has the owners, and the runs.
    pub owned: BTreeMap<Id, (Id, Lengths)>,
}

/// How a loop over places is cut: between two cuts each map that the loop stops for stays in one run. It is the same at each
/// tick.
pub struct Stretches {
    /// Where each stretch ends, and the next begins.
    pub ends: Vec<usize>,
}

impl Stretches {
    /// Those of a loop over so many places, or `None` when it stops for no map.
    pub fn new<'a>(places: usize, maps: impl Iterator<Item = &'a Lengths>) -> Option<Self> {
        let ends: BTreeSet<usize> = maps.flat_map(|runs| ends(runs, places)).collect();
        (!ends.is_empty()).then(|| Stretches {
            ends: ends.into_iter().collect(),
        })
    }

    /// The run of a map that each stretch is in, and last one that no stretch is in.
    pub fn runs(&self, runs: &Lengths) -> Vec<usize> {
        let begins = iter::once(0).chain(self.ends.iter().copied());
        begins.map(|begin| runs.owner(begin)).collect()
    }
}

/// Where the runs of a map end that have places, over all copies in so many places.
pub fn ends(runs: &Lengths, places: usize) -> BTreeSet<usize> {
    let all = 0..places / runs.places() * runs.ends.len();
    let ends = all.map(|run| runs.run(run).end);
    ends.filter(|end| *end > 0).collect()
}

/// The layers that steps work out, in their order.
pub fn layers(steps: &[Step]) -> Vec<Id> {
    listed(steps, &|step| match step {
        Step::Layer(id) | Step::Joins(id, _) => Some(*id),
        Step::When(..) | Step::Loop(_) => None,
    })
}

/// The layers that join the places of a loop, with their runs.
pub fn joins(steps: &[Step]) -> BTreeMap<Id, Lengths> {
    let joins = listed(steps, &|step| match step {
        Step::Joins(id, runs) => Some((*id, runs.clone())),
        Step::Layer(_) | Step::When(..) | Step::Loop(_) => None,
    });
    joins.into_iter().collect()
}

/// The truths that steps test.
pub fn tested(steps: &[Step]) -> Vec<Id> {
    listed(steps, &|step| match step {
        Step::When(truth, _, _) => Some(*truth),
        Step::Layer(_) | Step::Joins(..) | Step::Loop(_) => None,
    })
}

fn listed<'a, T>(steps: &'a [Step], of: &impl Fn(&'a Step) -> Option<T>) -> Vec<T> {
    let inside = |step: &'a Step| match step {
        Step::When(_, _, steps) | Step::Loop(Loop { steps, .. }) => listed(steps, of),
        Step::Layer(_) | Step::Joins(..) => vec![],
    };
    let all = steps.iter();
    all.flat_map(|step| of(step).into_iter().chain(inside(step)))
        .collect()
}

/// The truths that must be so for a layer to be heard, each at the place of the layer or at the one place that it has.
pub type Heard = BTreeSet<(Id, bool)>;

/// How many vectors must be worked out for one side of a choice alone, for eight places, so that a truth of several places is
/// tested. The processor guesses a test, and a wrong guess costs it as much as these.
const WORTH_A_TEST: usize = 8;

/// How many places the runs of a map that are not empty have, on average, so that a loop stops at each run to read what its
/// owner has, and to go past the run if it rests. The processor guesses whether it does, and with shorter runs wrong guesses
/// cost more than is saved.
const WORTH_A_STOP: usize = 24;

/// The layers whose values a loop reads from the owner of a run when it comes to the run. A run is whole eights, so a round
/// is in one, and whoever hears such a layer goes over its places in a loop.
fn owned<S: Set>(
    table: &Table<S>,
    sizes: &BTreeSet<usize>,
    clock: ClockName,
    roots: &BTreeSet<Id>,
) -> BTreeMap<Id, (Id, Lengths)> {
    let all = (0..table.nodes.len()).map(Id);
    let all = || all.clone().filter(|id| table.node(*id).clock == clock);
    let alone = all().filter(|id| joined_runs(table, sizes, *id).is_none());
    let in_runs = alone.flat_map(|id| table.hears(id));
    let in_runs: BTreeSet<Id> = in_runs
        .filter_map(|(part, runs)| runs.map(|_| part))
        .collect();
    let owned = all().filter_map(|id| {
        let Shape::Each(owners, runs) = table.node(id).shape() else {
            return None;
        };
        let has_row = roots.contains(&id) || in_runs.contains(&id);
        let is_owned = over(table, sizes, id).is_some() && stops(runs) && !has_row;
        is_owned.then(|| (id, (owners, runs.clone())))
    });
    owned.collect()
}

/// Whether a loop stops at the runs of a map: each is whole eights, and they are long enough.
pub fn stops(runs: &Lengths) -> bool {
    let some = runs.lengths().filter(|length| *length > 0).count();
    let whole = runs.lengths().all(|length| length.is_multiple_of(EIGHT));
    whole && some > 0 && runs.places() >= WORTH_A_STOP * some
}

impl Order {
    pub fn new<S: Compiles>(
        definition: &Definition<S>,
        sizes: &BTreeSet<usize>,
        clock: ClockName,
    ) -> Self {
        let table = &definition.table;
        let outputs = definition.outputs().map(|(id, _)| id);
        let cuts = definition.layers().filter(|(_, layer)| layer.is_cut());
        let taken = cuts.flat_map(|(id, _)| definition.parts(id));
        let roots = outputs.chain(taken);
        let roots = roots.filter(|id| table.node(*id).clock == clock);
        let roots: BTreeSet<Id> = roots.collect();
        let owned = owned(table, sizes, clock, &roots);
        let steps = steps(table, sizes, &owned, &roots);
        Order { steps, owned }
    }

    pub fn loops(&self) -> Vec<&Loop> {
        listed(&self.steps, &|step| match step {
            Step::Loop(looped) => Some(looped),
            Step::Layer(_) | Step::Joins(..) | Step::When(..) => None,
        })
    }

    /// What a layer hears, and in runs when it is not in its own place. Who hears an owned layer hears the owners.
    pub fn hears<S: Set>(&self, table: &Table<S>, id: Id) -> Vec<(Id, Option<Lengths>)> {
        let hears = table.hears(id).into_iter();
        let hears = hears.map(|(part, runs)| match self.owned.get(&part) {
            Some((owners, runs)) => (*owners, Some(runs.clone())),
            None => (part, runs),
        });
        hears.collect()
    }

    /// The owned layers that a loop with these steps hears or tests.
    pub fn owned_in<S: Set>(&self, table: &Table<S>, steps: &[Step]) -> BTreeSet<Id> {
        let heard = layers(steps).into_iter().flat_map(|id| table.parts(id));
        let heard = heard.chain(tested(steps));
        heard.filter(|id| self.owned.contains_key(id)).collect()
    }

    /// The maps at whose runs a loop stops, to go past one, to read what an owner has or to end a sum.
    pub fn maps<S: Set>(&self, table: &Table<S>, looped: &Loop) -> Vec<Lengths> {
        let asked = looped.versions.told().into_iter();
        let asked = asked.flat_map(|whole| whole.owners.asked());
        let asked = asked.map(|owner| owner.runs.clone());
        let owned = self.owned_in(table, &looped.steps).into_iter();
        let owned = owned.map(|id| self.owned[&id].1.clone());
        let joins = joins(&looped.steps).into_iter();
        // One that joins all places ends after the loop.
        let joins = joins.filter(|(id, _)| table.node(*id).places != 1);
        let joins = joins.map(|(_, runs)| runs);
        asked.chain(owned).chain(joins).collect()
    }
}

/// The steps that give each of `roots` its value. Each layer that they hear comes after its parts, inside the tests of the
/// truths without which nobody hears it. Layers with the same tests stand together where they can.
///
/// A layer that is heard only if a truth holds is a part of a layer that is heard only then, or a side of a choice on that
/// truth. So the tests of the truth itself are among the tests of the layer, and the truth is worked out before them.
///
/// The rows with a number of places that is in `sizes` are worked out in loops. A loop has layers with one number of places,
/// so each hears the others in its own place, and what it hears in runs of places comes from before the loop. A layer that
/// joins runs of these places is in the loop too when it [can](joined), and what hears it comes after the loop.
fn steps<S: Compiles>(
    table: &Table<S>,
    sizes: &BTreeSet<usize>,
    owned: &BTreeMap<Id, (Id, Lengths)>,
    roots: &BTreeSet<Id>,
) -> Vec<Step> {
    let over = |id: Id| over(table, sizes, id);
    let all = heard(table, sizes, roots);
    let heard = worth_a_test(table, &all);
    let in_loop = |truth: Id| table.node(truth).places != 1 && over(truth).is_some();
    let stands = |id: Id| over(id).filter(|_| !owned.contains_key(&id));
    // A loop stands in no test: it asks some truths of one place itself, and tests the others in its rounds.
    let outside = |id: Id, truth: Id| stands(id).is_none() && !in_loop(truth);
    let mut steps = in_order(table, sizes, &heard, outside, stands);
    each_loop(&mut steps, &|looped| {
        let layers = layers(&looped.steps).into_iter();
        let inside = layers.map(|id| (id, heard[&id].clone())).collect();
        looped.steps = in_order(table, sizes, &inside, |_, _| true, |_| None);
        looped.versions = versions::versions(table, &all, roots, &looped.steps, looped.places);
    });
    steps
}

fn each_loop(steps: &mut [Step], change: &impl Fn(&mut Loop)) {
    for step in steps {
        match step {
            Step::When(_, _, steps) => each_loop(steps, change),
            Step::Loop(looped) => change(looped),
            Step::Layer(_) | Step::Joins(..) => {}
        }
    }
}

/// The number of places of the loop that works a layer out, if one does.
fn over<S: Set>(table: &Table<S>, sizes: &BTreeSet<usize>, id: Id) -> Option<usize> {
    let places = table.node(id).places;
    let own = (sizes.contains(&places) && !spread(table, id)).then_some(places);
    let joined = joined_runs(table, sizes, id).map(|(places, _)| places);
    joined.or(own)
}

/// The runs that a layer joins in the loop over their places, if it can, and how many places these are. It hears nothing else, there
/// is a run, and each one is whole eights of places and has some. Then a place has the lane in its run that it has in the
/// round, whatever other runs the loop joins, and each run has a round after which it is at its end.
pub fn joined_runs<S: Set>(
    table: &Table<S>,
    sizes: &BTreeSet<usize>,
    id: Id,
) -> Option<(usize, Lengths)> {
    let Shape::Operation = table.node(id).shape() else {
        return None;
    };
    let hears = table.hears(id).into_iter();
    let hears = hears.map(|(part, runs)| Some((table.node(part).places, runs?)));
    let hears = hears.collect::<Option<Vec<_>>>()?;
    let ((places, runs), others) = hears.split_first()?;
    let whole = |length: usize| length > 0 && length.is_multiple_of(EIGHT);
    let one = others.iter().all(|other| *other == (*places, runs.clone()));
    let whole = *places > 0 && runs.lengths().all(whole);
    (one && whole && sizes.contains(places)).then(|| (*places, runs.clone()))
}

/// Where the next layer goes, the best first: in the loop that is open, in no loop, or in one that begins with it. So the
/// next loop has all it can.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Stands {
    InOpen,
    Alone,
    InNext,
}

/// The steps that work out these layers, each inside those of its tests that `tested` takes for it, and in a loop when `over`
/// says over how many places. A layer comes after the truths of its other tests too, because the loop that it is in tests
/// them.
fn in_order<S: Set>(
    table: &Table<S>,
    sizes: &BTreeSet<usize>,
    heard: &BTreeMap<Id, Heard>,
    tested: impl Fn(Id, Id) -> bool,
    over: impl Fn(Id) -> Option<usize>,
) -> Vec<Step> {
    let tests = heard.iter().map(|(id, tests)| {
        let tests = tests.iter().copied().filter(|test| tested(*id, test.0));
        (*id, tests.collect())
    });
    let opened: BTreeMap<Id, Heard> = tests.collect();
    let joined = |id: Id| joined_runs(table, sizes, id).is_some();
    let step = |id: Id| match joined_runs(table, sizes, id) {
        Some((_, runs)) => Step::Joins(id, runs),
        None => Step::Layer(id),
    };
    // How many layers each one waits for, and which wait for it.
    let mut waits = BTreeMap::new();
    let mut next = BTreeMap::<Id, Vec<Id>>::new();
    // Those that wait for nothing more, by their tests and by the places of their loop.
    let mut ready = BTreeMap::<(&Heard, Option<usize>), BTreeSet<Id>>::new();
    for (id, all) in heard {
        let parts = table.parts(*id).into_iter();
        let needs = parts.chain(all.iter().map(|(truth, _)| *truth));
        let needs: BTreeSet<Id> = needs.filter(|part| heard.contains_key(part)).collect();
        if needs.is_empty() {
            let group = (&opened[id], over(*id));
            ready.entry(group).or_default().insert(*id);
        }
        waits.insert(*id, needs.len());
        for need in needs {
            next.entry(need).or_default().push(*id);
        }
    }

    // The tests that are open, each with the steps before it.
    let (mut steps, mut open) = (vec![], Vec::<((Id, bool), Vec<Step>)>::new());
    let close = |steps: &mut Vec<Step>, ((truth, holds), before)| {
        let inside = std::mem::replace(steps, before);
        steps.push(Step::When(truth, holds, inside));
    };
    // How many are before each layer, and those of the loop that is open.
    let mut done = BTreeMap::<Id, usize>::new();
    let mut inside = BTreeSet::<Id>::new();
    // The first of those that need the fewest tests opened and closed, and of them of those that stand best.
    while let Some(((_, stands), id, stay, (tests, places))) = ready
        .iter()
        .filter_map(|((tests, places), ids)| {
            let stays = open.iter().take_while(|(test, _)| tests.contains(test));
            let stay = stays.count();
            let joins = |id: &&Id| {
                let mut heard = table.hears(**id).into_iter();
                joined(**id) || !heard.any(|(part, runs)| runs.is_some() && inside.contains(&part))
            };
            let (stands, first) = match (places, steps.last()) {
                (Some(places), Some(Step::Loop(open))) if *places == open.places => {
                    let joins = ids.iter().find(joins);
                    joins.map_or((Stands::InNext, ids.first()?), |id| (Stands::InOpen, id))
                }
                (None, _) => (Stands::Alone, ids.first()?),
                (Some(_), _) => (Stands::InNext, ids.first()?),
            };
            let tested = open.len() + tests.len() - 2 * stay;
            Some(((tested, stands), *first, stay, (*tests, *places)))
        })
        .min()
    {
        for test in open.drain(stay..).rev() {
            close(&mut steps, test);
        }
        let is_open = |test: &(Id, bool)| open.iter().any(|(open, _)| open == test);
        let mut begun: Vec<_> = tests.iter().filter(|test| !is_open(test)).collect();
        // One that another test stands inside is worked out first.
        begun.sort_by_key(|(truth, _)| done.get(truth));
        for test in begun {
            open.push((*test, std::mem::take(&mut steps)));
        }
        match (places, steps.last_mut()) {
            (None, _) => steps.push(step(id)),
            (Some(_), Some(Step::Loop(open))) if stands == Stands::InOpen => {
                open.steps.push(step(id));
                inside.insert(id);
            }
            (Some(places), _) => {
                let steps_in = vec![step(id)];
                steps.push(Step::Loop(Loop {
                    places,
                    steps: steps_in,
                    versions: Versions::default(),
                }));
                inside = BTreeSet::from([id]);
            }
        }
        done.insert(id, done.len());
        if let Entry::Occupied(mut group) = ready.entry((tests, places)) {
            group.get_mut().remove(&id);
            if group.get().is_empty() {
                group.remove();
            }
        }
        for after in next.remove(&id).into_iter().flatten() {
            let left = waits.get_mut(&after).expect("each layer waits");
            *left -= 1;
            if *left == 0 {
                let group = (&opened[&after], over(after));
                ready.entry(group).or_default().insert(after);
            }
        }
    }
    for test in open.into_iter().rev() {
        close(&mut steps, test);
    }
    steps
}

/// Whether a layer is one value in each place, so that no loop is needed for it.
pub fn spread<S: Set>(table: &Table<S>, id: Id) -> bool {
    let Shape::Each(one, _) = table.node(id).shape() else {
        return false;
    };
    let node = table.node(one);
    node.places == 1 || matches!(node.shape(), Shape::Is) || spread(table, one)
}

/// Each layer that `roots` hear in the same tick, but those that have their value before it.
fn heard<S: Compiles>(
    table: &Table<S>,
    sizes: &BTreeSet<usize>,
    roots: &BTreeSet<Id>,
) -> BTreeMap<Id, Heard> {
    let mut heard = BTreeMap::new();
    // Adds a hearer of `id` that is heard itself when `tests` are so.
    let hear = |heard: &mut BTreeMap<Id, Heard>, id: Id, tests: &Heard| {
        let node = table.node(id);
        match node.shape() {
            Shape::Is | Shape::Earlier(_) => return,
            // A loop finds an input in the block.
            Shape::Input if sizes.contains(&node.places) => return,
            Shape::Input
            | Shape::Choose { .. }
            | Shape::Each(..)
            | Shape::Operation
            | Shape::Output { .. } => {}
        }
        let tests = tests.iter().copied();
        let tests = tests.filter(|(truth, _)| can_test(table, sizes, *truth, id));
        let tests = tests.collect::<Heard>();
        heard
            .entry(id)
            .and_modify(|before| *before = before.intersection(&tests).copied().collect())
            .or_insert(tests);
    };
    for id in roots {
        hear(&mut heard, *id, &Heard::new());
    }
    // The parts of a layer are before it, so all that hear a layer have been here when it comes.
    for id in (0..table.nodes.len()).rev().map(Id) {
        let Some(tests) = heard.get(&id).cloned() else {
            continue;
        };
        if let Shape::Choose {
            when,
            then,
            otherwise,
        } = table.node(id).shape()
        {
            hear(&mut heard, when, &tests);
            for (side, holds) in [(then, true), (otherwise, false)] {
                let mut tests = tests.clone();
                tests.insert((source(table, when), holds));
                hear(&mut heard, side, &tests);
            }
        } else {
            for (part, runs) in table.hears(id) {
                let mut tests = tests.clone();
                if runs.is_some() {
                    tests.retain(|(truth, _)| table.node(*truth).places == 1);
                }
                hear(&mut heard, part, &tests);
            }
        }
    }
    heard
}

/// The same with those tests alone that save more than they cost.
fn worth_a_test<S: Compiles>(table: &Table<S>, heard: &BTreeMap<Id, Heard>) -> BTreeMap<Id, Heard> {
    let mut heard = heard.clone();
    let mut vectors = BTreeMap::<(Id, bool), usize>::new();
    for (id, tests) in &heard {
        let (lane, _) = S::answer(&table.node(*id).layer, Begins);
        for test in tests {
            *vectors.entry(*test).or_default() += super::vectors(lane, EIGHT);
        }
    }
    for tests in heard.values_mut() {
        let worth = |test: &_| vectors[test] >= WORTH_A_TEST;
        tests.retain(|test| table.node(test.0).places == 1 || worth(test));
    }
    heard
}

/// Whether a truth can be tested where a layer is worked out: it has one place, or it has some, and the layer has as many and
/// is worked out with them. A layer that joins places has its own only at the ends of runs.
fn can_test<S: Set>(table: &Table<S>, sizes: &BTreeSet<usize>, truth: Id, id: Id) -> bool {
    let places = |id: Id| table.node(id).places;
    let over = |id: Id| over(table, sizes, id);
    let with = || (places(truth), over(truth)) == (places(id), over(id));
    let some = places(truth) > 0;
    places(truth) == 1 || (some && joined_runs(table, sizes, id).is_none() && with())
}

/// The layer that a truth has its values from: when all its places have the value of one, that one.
pub fn source<S: Set>(table: &Table<S>, truth: Id) -> Id {
    match table.node(truth).shape() {
        Shape::Each(one, _) if table.node(one).places == 1 => source(table, one),
        Shape::Is
        | Shape::Input
        | Shape::Choose { .. }
        | Shape::Earlier(_)
        | Shape::Each(..)
        | Shape::Operation
        | Shape::Output { .. } => truth,
    }
}
