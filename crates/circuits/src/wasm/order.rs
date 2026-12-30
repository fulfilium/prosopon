//! In which order the layers of a tick are worked out, and inside which tests.

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};

use super::bytes::EIGHT;
use super::{Begins, Compiles};
use crate::circuit::Table;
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
    /// These, for eight of so many places and then for the next eight. Each layer in them has so many places or joins them.
    Loop(usize, Vec<Step>),
}

/// The layers that steps work out, in their order.
pub fn layers(steps: &[Step]) -> Vec<Id> {
    listed(steps, &|step| match step {
        Step::Layer(id) | Step::Joins(id, _) => Some(*id),
        Step::When(..) | Step::Loop(..) => None,
    })
}

/// The layers that join the places of a loop, with their runs.
pub fn joins(steps: &[Step]) -> BTreeMap<Id, Lengths> {
    let joins = listed(steps, &|step| match step {
        Step::Joins(id, runs) => Some((*id, runs.clone())),
        Step::Layer(_) | Step::When(..) | Step::Loop(..) => None,
    });
    joins.into_iter().collect()
}

/// The truths that steps test.
pub fn tested(steps: &[Step]) -> Vec<Id> {
    listed(steps, &|step| match step {
        Step::When(truth, _, _) => Some(*truth),
        Step::Layer(_) | Step::Joins(..) | Step::Loop(..) => None,
    })
}

fn listed<T>(steps: &[Step], of: &impl Fn(&Step) -> Option<T>) -> Vec<T> {
    let inside = |step: &Step| match step {
        Step::When(_, _, steps) | Step::Loop(_, steps) => listed(steps, of),
        Step::Layer(_) | Step::Joins(..) => vec![],
    };
    let all = steps.iter();
    all.flat_map(|step| of(step).into_iter().chain(inside(step)))
        .collect()
}

/// The truths that must be so for a layer to be heard, each at the place of the layer or at the one place that it has.
type Heard = BTreeSet<(Id, bool)>;

/// How many vectors must be worked out for one side of a choice alone, for eight places, so that a truth of several places is
/// tested. The processor guesses a test, and a wrong guess costs it as much as these.
const WORTH_A_TEST: usize = 8;

/// The steps that give each of `roots` its value. Each layer that they hear comes after its parts, inside the tests of the
/// truths without which nobody hears it. Layers with the same tests stand together where they can.
///
/// A layer that is heard only if a truth holds is a part of a layer that is heard only then, or a side of a choice on that
/// truth. So the tests of the truth itself are among the tests of the layer, and the truth is worked out before them.
///
/// The rows with a number of places that is in `sizes` are worked out in loops. A loop has layers with one number of places,
/// so each hears the others in its own place, and what it hears in runs of places comes from before the loop. A layer that
/// joins runs of these places is in the loop too when it [can](joined), and what hears it comes after the loop.
pub fn steps<S: Compiles>(
    table: &Table<S>,
    sizes: &BTreeSet<usize>,
    roots: impl Iterator<Item = Id>,
) -> Vec<Step> {
    let over = |id: Id| over(table, sizes, id);
    let heard = heard(table, sizes, roots);
    let in_loop = |truth: Id| table.node(truth).places != 1 && over(truth).is_some();
    let mut steps = in_order(table, sizes, &heard, |truth| !in_loop(truth), over);
    loops(&mut steps, &|steps| {
        let layers = layers(steps).into_iter();
        let inside = layers.map(|id| (id, heard[&id].clone())).collect();
        in_order(table, sizes, &inside, in_loop, |_| None)
    });
    steps
}

/// Puts what `inside` gives for the steps of each loop in their place.
fn loops(steps: &mut [Step], inside: &impl Fn(&[Step]) -> Vec<Step>) {
    for step in steps {
        match step {
            Step::When(_, _, steps) => loops(steps, inside),
            Step::Loop(_, steps) => *steps = inside(steps),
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

/// The steps that work out these layers, each inside those of its tests whose truth `tested` takes, and in a loop when `over`
/// says over how many places. A layer comes after the truths of its other tests too, because the loop that it is in tests
/// them.
fn in_order<S: Set>(
    table: &Table<S>,
    sizes: &BTreeSet<usize>,
    heard: &BTreeMap<Id, Heard>,
    tested: impl Fn(Id) -> bool,
    over: impl Fn(Id) -> Option<usize>,
) -> Vec<Step> {
    let tests = heard.iter().map(|(id, tests)| {
        let tests = tests.iter().copied().filter(|(truth, _)| tested(*truth));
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
                (Some(places), Some(Step::Loop(open, _))) if places == open => {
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
            (Some(_), Some(Step::Loop(_, layers))) if stands == Stands::InOpen => {
                layers.push(step(id));
                inside.insert(id);
            }
            (Some(places), _) => {
                steps.push(Step::Loop(places, vec![step(id)]));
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
    roots: impl Iterator<Item = Id>,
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
        hear(&mut heard, id, &Heard::new());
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
fn source<S: Set>(table: &Table<S>, truth: Id) -> Id {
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
