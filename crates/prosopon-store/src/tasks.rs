//! The tasks, as the one shared part of a page: each has a title and stands open, done, or in dispute.
//!
//! The part's own `apply` (the page's level) is last-writer-wins on one task. The store keeps every event, so
//! two devices that took and undid one task at once leave two latest events, and reading them is the only place
//! `Disputed` comes from: it is how the part is a multi-value register.

use std::collections::{BTreeMap, BTreeSet};

use prodrome::composed::Composed;
use prodrome::event::{Hash, TodoEvent};
use prodrome::reference::Todo;
use prodrome::schema::both::Both;
use prodrome::schema::side::Side;
use prodrome_wasm_exports::Replica;
use viewtree::state::{Part, Writers};

/// The schema every task store is read at.
pub type Kind = Composed<Todo>;

/// Where a task stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    Open,
    Done,
    /// Two devices said different things at once. The page draws it open, so a press settles it.
    Disputed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Task {
    pub title: String,
    pub standing: Standing,
}

/// What a person does to the tasks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Add { id: String, title: String },
    Take { id: String },
    Undo { id: String },
}

pub struct Tasks;

impl Part for Tasks {
    type Value = BTreeMap<String, Task>;
    type Event = Event;
    type Key = String;
    const WRITERS: Writers = Writers::MultiValue;

    fn apply(value: &mut Self::Value, event: &Event) {
        match event {
            Event::Add { id, title } => {
                value.entry(id.clone()).or_insert_with(|| Task {
                    title: title.clone(),
                    standing: Standing::Open,
                });
            }
            Event::Take { id } => stand(value, id, Standing::Done),
            Event::Undo { id } => stand(value, id, Standing::Open),
        }
    }

    fn key(event: &Event) -> String {
        match event {
            Event::Add { id, .. } | Event::Take { id } | Event::Undo { id } => id.clone(),
        }
    }
}

fn stand(value: &mut BTreeMap<String, Task>, id: &str, standing: Standing) {
    if let Some(task) = value.get_mut(id) {
        task.standing = standing;
    }
}

/// The tasks a replica holds, read from its history: a task's title is its creation, and it stands by the latest
/// lifecycle events, those no other lifecycle event of the task has in its past.
///
/// This is a small read of the one thing the page needs. The library's `view::Entry` reads the same register with
/// all its pricing and notices, behind the fetch pipeline this page has no use for.
///
/// # Errors
///
/// The replica's objects have no honest reading.
pub fn read(replica: &Replica<Kind>) -> Result<BTreeMap<String, Task>, String> {
    let read = replica.read()?;
    let mut titles: BTreeMap<String, String> = BTreeMap::new();
    let mut lifecycle: BTreeMap<String, Vec<(Hash, Standing)>> = BTreeMap::new();
    for node in read.nodes {
        let Some(Side::Left(event)) = node.event().map(Both::side) else {
            continue;
        };
        match event {
            TodoEvent::Created(made) => {
                titles.insert(made.todo.to_string(), made.text.clone());
            }
            TodoEvent::Completed(l) => lifecycle
                .entry(l.todo.to_string())
                .or_default()
                .push((*node.name(), Standing::Done)),
            TodoEvent::Reopened(l) => lifecycle
                .entry(l.todo.to_string())
                .or_default()
                .push((*node.name(), Standing::Open)),
            TodoEvent::Cancelled(_)
            | TodoEvent::Tended(_)
            | TodoEvent::SpecRevised(_)
            | TodoEvent::EffectsRevised(_)
            | TodoEvent::EntryRevised(_)
            | TodoEvent::Authored(_) => {}
        }
    }
    let parents: BTreeMap<Hash, Vec<Hash>> = read
        .nodes
        .iter()
        .map(|n| (*n.name(), n.parents().to_vec()))
        .collect();
    Ok(titles
        .into_iter()
        .map(|(id, title)| {
            let events = lifecycle.remove(&id).unwrap_or_default();
            let before: BTreeSet<Hash> = read.dag.closure(
                events
                    .iter()
                    .flat_map(|(name, _)| parents.get(name).into_iter().flatten().copied()),
            );
            let latest: Vec<Standing> = events
                .iter()
                .filter(|(name, _)| !before.contains(name))
                .map(|(_, standing)| *standing)
                .collect();
            let standing = match (
                latest.contains(&Standing::Done),
                latest.contains(&Standing::Open),
            ) {
                (true, true) => Standing::Disputed,
                (true, false) => Standing::Done,
                (false, _) => Standing::Open,
            };
            (id, Task { title, standing })
        })
        .collect())
}
