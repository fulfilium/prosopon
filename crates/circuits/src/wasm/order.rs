//! In which order the layers of a tick are worked out, and inside which tests.

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};

use crate::circuit::Table;
use crate::layer::{Id, Shape};
use crate::set::Set;
use crate::spans::Lengths;

/// A step of a tick.
pub enum Step {
    /// The steps up to its [`Step::Close`] are taken when the truth, a layer of one place, is this.
    When(Id, bool),
    Close,
    Layer(Id),
    /// These layers, each with so many places, for eight places and then for the next eight.
    Loop(usize, Vec<Id>),
}

/// The truths that must be so for a layer to be heard.
type Heard = BTreeSet<(Id, bool)>;

/// The steps that give each of `roots` its value. Each layer that they hear comes after its parts, inside the tests of the
/// truths without which nobody hears it. Layers with the same tests stand together where they can.
///
/// A layer that is heard only if a truth holds is a part of a layer that is heard only then, or a side of a choice on that
/// truth. So the tests of the truth itself are among the tests of the layer, and the truth is worked out before them.
///
/// The rows with a number of places that is in `sizes` are worked out in loops. A loop has layers with one number of places,
/// so each hears the others in its own place, and what it hears in runs of places comes from before the loop.
pub fn steps<S: Set>(
    table: &Table<S>,
    sizes: &BTreeSet<usize>,
    roots: impl Iterator<Item = Id>,
) -> Vec<Step> {
    let heard = heard(table, sizes, roots);
    let over = |id: Id| {
        let places = table.node(id).places;
        (sizes.contains(&places) && !spread(table, id)).then_some(places)
    };
    // How many layers each one waits for, and which wait for it.
    let mut waits = BTreeMap::new();
    let mut next = BTreeMap::<Id, Vec<Id>>::new();
    // Those that wait for nothing more, by their tests and by the places of their loop.
    let mut ready = BTreeMap::<(&Heard, Option<usize>), BTreeSet<Id>>::new();
    for (id, tests) in &heard {
        let parts = table.parts(*id).into_iter();
        let needs = parts.chain(tests.iter().map(|(truth, _)| *truth));
        let needs: BTreeSet<Id> = needs.filter(|part| heard.contains_key(part)).collect();
        if needs.is_empty() {
            ready.entry((tests, over(*id))).or_default().insert(*id);
        }
        waits.insert(*id, needs.len());
        for need in needs {
            next.entry(need).or_default().push(*id);
        }
    }

    let (mut steps, mut open) = (vec![], Vec::<(Id, bool)>::new());
    // In which step each layer is, and how many are before it.
    let mut done = BTreeMap::<Id, (usize, usize)>::new();
    // The first of those that need the fewest tests opened and closed: of the loop that is open, or else of no loop, so that
    // the next loop has all it can.
    while let Some(((_, opens), id, stay, (tests, places))) = ready
        .iter()
        .filter_map(|((tests, places), ids)| {
            let stay = open.iter().take_while(|test| tests.contains(test)).count();
            let joins = |id: &&Id| {
                let inside = |(part, runs): (Id, Option<Lengths>)| {
                    let (step, _) = done.get(&part)?;
                    runs.map(|_| step + 1 == steps.len())
                };
                !table
                    .hears(**id)
                    .into_iter()
                    .filter_map(inside)
                    .any(|is| is)
            };
            let (opens, first) = match (places, steps.last()) {
                (Some(places), Some(Step::Loop(open, _))) if places == open => {
                    let joins = ids.iter().find(joins);
                    joins.map_or((2, ids.first()?), |id| (0, id))
                }
                (None, _) => (1, ids.first()?),
                (Some(_), _) => (2, ids.first()?),
            };
            let tested = open.len() + tests.len() - 2 * stay;
            Some(((tested, opens), *first, stay, (*tests, *places)))
        })
        .min()
    {
        steps.extend(open.drain(stay..).map(|_| Step::Close));
        let mut opened: Vec<_> = tests.iter().filter(|test| !open.contains(test)).collect();
        // One that another test stands inside is worked out first.
        opened.sort_by_key(|(truth, _)| done.get(truth));
        for (truth, holds) in opened {
            open.push((*truth, *holds));
            steps.push(Step::When(*truth, *holds));
        }
        match (places, steps.last_mut()) {
            (None, _) => steps.push(Step::Layer(id)),
            (Some(places), Some(Step::Loop(open, layers))) if places == *open && opens == 0 => {
                layers.push(id);
            }
            (Some(places), _) => steps.push(Step::Loop(places, vec![id])),
        }
        done.insert(id, (steps.len() - 1, done.len()));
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
                let group = (&heard[&after], over(after));
                ready.entry(group).or_default().insert(after);
            }
        }
    }
    steps.extend(open.iter().map(|_| Step::Close));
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
fn heard<S: Set>(
    table: &Table<S>,
    sizes: &BTreeSet<usize>,
    roots: impl Iterator<Item = Id>,
) -> BTreeMap<Id, Heard> {
    let mut heard = BTreeMap::new();
    let hear = |heard: &mut _, id: Id, tests: &_| {
        // A loop finds an input in the block.
        let node = table.node(id);
        if !(matches!(node.shape(), Shape::Input) && sizes.contains(&node.places)) {
            hear(table, heard, id, tests);
        }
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
                tests.extend(single(table, when).map(|truth| (truth, holds)));
                hear(&mut heard, side, &tests);
            }
        } else {
            for part in table.parts(id) {
                hear(&mut heard, part, &tests);
            }
        }
    }
    heard
}

fn hear<S: Set>(table: &Table<S>, heard: &mut BTreeMap<Id, Heard>, id: Id, tests: &Heard) {
    match table.node(id).shape() {
        Shape::Is | Shape::Earlier(_) => {}
        Shape::Input
        | Shape::Choose { .. }
        | Shape::Each(..)
        | Shape::Operation
        | Shape::Output { .. } => {
            heard
                .entry(id)
                .and_modify(|before| *before = before.intersection(tests).copied().collect())
                .or_insert_with(|| tests.clone());
        }
    }
}

/// The layer with one place that a truth has in all its places, if there is one: a choice between places cannot be tested.
fn single<S: Set>(table: &Table<S>, truth: Id) -> Option<Id> {
    match table.node(truth).shape() {
        Shape::Each(one, _) => single(table, one),
        Shape::Is
        | Shape::Input
        | Shape::Choose { .. }
        | Shape::Earlier(_)
        | Shape::Operation
        | Shape::Output { .. } => (table.node(truth).places == 1).then_some(truth),
    }
}
