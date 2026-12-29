//! In which order the layers of a tick are worked out, and inside which tests.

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
    let mut waits: BTreeMap<Id, BTreeSet<Id>> = BTreeMap::new();
    for (id, tests) in &heard {
        let parts = table.parts(*id).into_iter();
        let needs = parts.chain(tests.iter().map(|(truth, _)| *truth));
        waits.insert(*id, needs.filter(|part| heard.contains_key(part)).collect());
    }

    let (mut steps, mut open) = (vec![], Vec::<(Id, bool)>::new());
    let mut done = BTreeMap::new();
    while let Some((id, stay)) = waits
        .iter()
        .filter(|(_, needs)| needs.iter().all(|need| done.contains_key(need)))
        .map(|(id, _)| {
            let tests = &heard[id];
            let stay = open.iter().take_while(|test| tests.contains(test)).count();
            (open.len() + tests.len() - 2 * stay, *id, stay)
        })
        .min()
        .map(|(_, id, stay)| (id, stay))
    {
        steps.extend(open.drain(stay..).map(|_| Step::Close));
        let mut tests: Vec<_> = heard[&id]
            .iter()
            .filter(|test| !open.contains(test))
            .collect();
        // One that another test stands inside is worked out first.
        tests.sort_by_key(|(truth, _)| done.get(truth));
        for (truth, holds) in tests {
            open.push((*truth, *holds));
            steps.push(Step::When(*truth, *holds));
        }
        steps.push(Step::Layer(id));
        done.insert(id, done.len());
        waits.remove(&id);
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
