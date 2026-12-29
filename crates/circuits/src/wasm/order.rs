//! In which order the layers of a tick are worked out, and inside which tests.

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};

use crate::circuit::Table;
use crate::layer::{Id, Shape};
use crate::set::Set;

/// A step of a tick.
pub enum Step {
    /// The steps up to its [`Step::Close`] are taken when the truth, a layer of one place, is this.
    When(Id, bool),
    Close,
    Layer(Id),
}

/// The truths that must be so for a layer to be heard.
type Heard = BTreeSet<(Id, bool)>;

/// The steps that give each of `roots` its value. Each layer that they hear comes after its parts, inside the tests of the
/// truths without which nobody hears it. Layers with the same tests stand together where they can.
///
/// A layer that is heard only if a truth holds is a part of a layer that is heard only then, or a side of a choice on that
/// truth. So the tests of the truth itself are among the tests of the layer, and the truth is worked out before them.
pub fn steps<S: Set>(table: &Table<S>, roots: impl Iterator<Item = Id>) -> Vec<Step> {
    let heard = heard(table, roots);
    // How many layers each one waits for, and which wait for it.
    let mut waits = BTreeMap::new();
    let mut next = BTreeMap::<Id, Vec<Id>>::new();
    // Those that wait for nothing more, by their tests.
    let mut ready = BTreeMap::<&Heard, BTreeSet<Id>>::new();
    for (id, tests) in &heard {
        let parts = table.parts(*id).into_iter();
        let needs = parts.chain(tests.iter().map(|(truth, _)| *truth));
        let needs: BTreeSet<Id> = needs.filter(|part| heard.contains_key(part)).collect();
        if needs.is_empty() {
            ready.entry(tests).or_default().insert(*id);
        }
        waits.insert(*id, needs.len());
        for need in needs {
            next.entry(need).or_default().push(*id);
        }
    }

    let (mut steps, mut open) = (vec![], Vec::<(Id, bool)>::new());
    let mut done = BTreeMap::new();
    // The first of those that need the fewest tests opened and closed.
    while let Some((_, id, stay, tests)) = ready
        .iter()
        .filter_map(|(tests, ids)| {
            let stay = open.iter().take_while(|test| tests.contains(test)).count();
            let first = ids.first()?;
            Some((open.len() + tests.len() - 2 * stay, *first, stay, *tests))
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
        steps.push(Step::Layer(id));
        done.insert(id, done.len());
        if let Entry::Occupied(mut group) = ready.entry(tests) {
            group.get_mut().remove(&id);
            if group.get().is_empty() {
                group.remove();
            }
        }
        for after in next.remove(&id).into_iter().flatten() {
            let left = waits.get_mut(&after).expect("each layer waits");
            *left -= 1;
            if *left == 0 {
                ready.entry(&heard[&after]).or_default().insert(after);
            }
        }
    }
    steps.extend(open.iter().map(|_| Step::Close));
    steps
}

/// Each layer that `roots` hear in the same tick, but those that have their value before it.
fn heard<S: Set>(table: &Table<S>, roots: impl Iterator<Item = Id>) -> BTreeMap<Id, Heard> {
    let mut heard = BTreeMap::new();
    for id in roots {
        hear(table, &mut heard, id, &Heard::new());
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
            hear(table, &mut heard, when, &tests);
            for (side, holds) in [(then, true), (otherwise, false)] {
                let mut tests = tests.clone();
                tests.extend(single(table, when).map(|truth| (truth, holds)));
                hear(table, &mut heard, side, &tests);
            }
        } else {
            for part in table.parts(id) {
                hear(table, &mut heard, part, &tests);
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
        | Shape::Each(_)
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
        Shape::Each(one) => single(table, one),
        Shape::Is
        | Shape::Input
        | Shape::Choose { .. }
        | Shape::Earlier(_)
        | Shape::Operation
        | Shape::Output { .. } => (table.node(truth).places == 1).then_some(truth),
    }
}
