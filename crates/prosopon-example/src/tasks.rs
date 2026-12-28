//! The tasks, the one shared part of the page: each has a title and stands open, done, or in dispute. They are
//! written to a Prodrome store in the reference todo schema.
//!
//! The part's own `apply` is last-writer-wins on one task. The store keeps every event, so two devices that took and
//! undid one task at once leave two latest events, and reading them is the only place `Disputed` comes from.

use std::collections::{BTreeMap, BTreeSet};

use prodrome::composed::{self, Composed};
use prodrome::event::{EventKind, Hash, canonical, mk_completed, mk_created, mk_reopened};
use prodrome::literal::Datetime;
use prodrome::reference::Todo;
use prodrome::schema::Schema;
use prodrome::schema::both::Both;
use prodrome::schema::side::Side;
use prosopon_store::objects::History;
use prosopon_store::proof::Session;
use prosopon_store::shelf::{Folded, Recorded};
use serde::{Deserialize, Serialize};
use viewtree::state::{Part, Writers};

/// The schema the tasks are written in.
pub type Kind = Composed<Todo>;

/// Where a task stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Standing {
    Open,
    Done,
    /// Two devices said different things at once. The page draws it open, so a press settles it.
    Disputed,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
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

    fn shows(tasks: &Self::Value, id: &String) -> bool {
        tasks.contains_key(id)
    }
}

fn stand(value: &mut BTreeMap<String, Task>, id: &str, standing: Standing) {
    if let Some(task) = value.get_mut(id) {
        task.standing = standing;
    }
}

/// # Errors
/// The reference todo schema is not admitted.
pub fn vocabulary() -> Result<<Kind as Schema>::Vocabulary, String> {
    composed::vocabulary::<Todo>().map_err(|e| e.to_string())
}

impl Recorded for Tasks {
    type Kind = Kind;

    fn print(event: &Event, at: Datetime, actor: &str) -> Result<String, String> {
        let made = match event {
            Event::Add { id, title } => mk_created::<Todo>(id, at, actor, title, ""),
            Event::Take { id } => mk_completed::<Todo>(id, at, actor, ""),
            Event::Undo { id } => mk_reopened::<Todo>(id, at, actor, ""),
        }
        .map_err(|e| e.to_string())?;
        Ok(canonical(
            &Both::<_, prodrome::definitions::Definitions>::of(Side::Left(made)),
        ))
    }

    fn event(recorded: &Kind) -> Option<Event> {
        let Side::Left(event) = recorded.side() else {
            return None;
        };
        let id = event.header.todo.to_string();
        match &event.kind {
            EventKind::Created { text, .. } => Some(Event::Add {
                id,
                title: text.clone(),
            }),
            EventKind::Completed { .. } => Some(Event::Take { id }),
            EventKind::Reopened { .. } => Some(Event::Undo { id }),
            EventKind::Cancelled { .. }
            | EventKind::Tended { .. }
            | EventKind::SpecRevised { .. }
            | EventKind::EffectsRevised { .. }
            | EventKind::EntryRevised(_)
            | EventKind::Authored(_) => None,
        }
    }
}

impl Folded<Tasks> for Tasks {
    /// A task's title is its creation, and it stands by the latest lifecycle events: those no other lifecycle
    /// event of the task has in its past.
    fn read(history: &History<'_, Kind, Session>) -> Result<BTreeMap<String, Task>, String> {
        let nodes = history.dag().nodes().map_err(|e| e.to_string())?;
        let mut titles: BTreeMap<String, String> = BTreeMap::new();
        let mut lifecycle: BTreeMap<String, Vec<(Hash, Standing)>> = BTreeMap::new();
        for node in &nodes {
            match node.event().and_then(Self::event) {
                Some(Event::Add { id, title }) => {
                    titles.insert(id, title);
                }
                Some(Event::Take { id }) => lifecycle
                    .entry(id)
                    .or_default()
                    .push((*node.name(), Standing::Done)),
                Some(Event::Undo { id }) => lifecycle
                    .entry(id)
                    .or_default()
                    .push((*node.name(), Standing::Open)),
                None => {}
            }
        }
        let parents: BTreeMap<Hash, Vec<Hash>> = nodes
            .iter()
            .map(|n| (*n.name(), n.parents().to_vec()))
            .collect();
        Ok(titles
            .into_iter()
            .map(|(id, title)| {
                let events = lifecycle.remove(&id).unwrap_or_default();
                let before: BTreeSet<Hash> = history.dag().closure(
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
}
