//! What a device holds of a shared store of tasks: every object it has, which of them it wrote itself, how far
//! the store of record has taken the history, and whether the store can be reached.
//!
//! Two shelves that have heard the same objects and the same frontiers read the same tasks, in any order of
//! arrival: both are unions. A write is read at once, from the replica, and its gap is read from the store's
//! last word.

use std::collections::{BTreeMap, BTreeSet};

use chrono::{DateTime, Datelike as _, Timelike as _};
use prodrome::composed;
use prodrome::event::Hash;
use prodrome::event::{
    Envelope, canonical, canonical_envelope, mk_completed, mk_created, mk_reopened, seal_hash,
};
use prodrome::genesis::mk_genesis;
use prodrome::literal::Datetime;
use prodrome::reference::Todo;
use prodrome::schema::both::Both;
use prodrome::schema::side::Side;
use prodrome::store::{MemoryStore, Replica as _, Sender};
use prodrome_json::FromJson;
use prodrome_wasm_exports::{Replica, append};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use viewtree::state::{Gap, KnownPart, ObjectKey, Unsettled};
use viewtree::{At, Turn};

use crate::covers::{covers, refusals};
use crate::tasks::{self, Event, Kind, Tasks};

/// One object of the store as it travels: its name, its print, and, once the store of record has refused it,
/// the store's words.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, FromJson)]
pub struct Object {
    pub hash: String,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refused: Option<String>,
}

/// Whether the store of record can be reached.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    Online,
    Offline,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Own {
    row: String,
    at: u64,
}

/// The replica is read from the objects held whenever it is needed, so a shelf is a plain value that clones.
#[derive(Clone)]
pub struct Shelf {
    /// Whose writes these are.
    actor: String,
    /// The wall clock, in ms since 1970, when the page's clock read zero.
    epoch: u64,
    held: BTreeMap<String, Object>,
    own: BTreeMap<String, Own>,
    /// The heads the store of record has said its history reaches.
    frontier: BTreeSet<String>,
    reach: Reach,
}

/// The first object of the store of record named `store`: every history of its tasks is written over it.
///
/// # Errors
///
/// The genesis has no honest print.
pub fn genesis(store: &str) -> Result<Object, String> {
    let genesis: Envelope<Kind> =
        Envelope::Genesis(mk_genesis(store, &"0".repeat(32)).map_err(|e| e.to_string())?);
    let name = seal_hash(&genesis);
    let print = canonical_envelope(&genesis).into_bytes();
    MemoryStore::<Kind>::at(composed::vocabulary::<Todo>().map_err(|e| e.to_string())?)
        .receive([name].into(), &|_| Some(print.clone()), Sender::Stranger)
        .map_err(|e| e.to_string())?;
    Ok(Object {
        hash: name.to_hex(),
        text: String::from_utf8(print).map_err(|e| e.to_string())?,
        refused: None,
    })
}

fn replica_of(held: &BTreeMap<String, Object>) -> Result<Replica<Kind>, String> {
    let objects: Vec<&Object> = held.values().collect();
    Replica::<Kind>::composed(&json!(objects).to_string(), Sender::Stranger)
}

/// The instant `ms` after 1970. It is stamped data, and orders nothing.
fn instant(ms: u64) -> Result<Datetime, String> {
    let ms = i64::try_from(ms).map_err(|e| e.to_string())?;
    let when = DateTime::from_timestamp_millis(ms)
        .ok_or("the clock is past the calendar")?
        .naive_utc();
    Datetime::new(
        when.year(),
        when.month(),
        when.day(),
        when.hour(),
        when.minute(),
        when.second(),
        when.nanosecond() / 1_000,
    )
    .map_err(|e| e.to_string())
}

impl Shelf {
    /// A shelf that holds nothing and reaches the store. Its writes are `actor`'s, and the page's clock read zero
    /// at `epoch` ms since 1970.
    #[must_use]
    pub fn empty(actor: &str, epoch: u64) -> Self {
        Self {
            actor: actor.to_owned(),
            epoch,
            held: BTreeMap::new(),
            own: BTreeMap::new(),
            frontier: BTreeSet::new(),
            reach: Reach::Online,
        }
    }

    pub fn reach(&mut self, reach: Reach) {
        self.reach = reach;
    }

    /// Takes in what the store of record sent: its objects, and the heads its history now reaches.
    ///
    /// # Errors
    ///
    /// The objects held have no honest reading. The shelf keeps what it held before.
    pub fn join(&mut self, objects: Vec<Object>, heads: Vec<String>) -> Result<(), String> {
        let mut held = self.held.clone();
        for object in objects {
            let there = held.entry(object.hash.clone()).or_insert_with(|| Object {
                refused: None,
                ..object.clone()
            });
            there.refused = there.refused.take().or(object.refused);
        }
        replica_of(&held)?;
        self.held = held;
        self.frontier.extend(heads);
        Ok(())
    }

    /// The person's act on the tasks, written over everything the shelf holds, at `now` ms on the page's clock.
    ///
    /// # Errors
    ///
    /// The event has no honest print, or the store would refuse it on its face: a task that is not there.
    pub fn write(&mut self, event: &Event, now: u64) -> Result<(), String> {
        // The store names an event by what it says, so two taps that say the same thing in the same instant would
        // be one event. Each write is stamped a millisecond after the person's last, at the least.
        let now = self
            .own
            .values()
            .map(|o| o.at)
            .max()
            .map_or(now, |last| now.max(last + 1));
        let at = instant(self.epoch.saturating_add(now))?;
        let actor = self.actor.as_str();
        let made = match event {
            Event::Add { id, title } => mk_created::<Todo>(id, at, actor, title, ""),
            Event::Take { id } => mk_completed::<Todo>(id, at, actor, ""),
            Event::Undo { id } => mk_reopened::<Todo>(id, at, actor, ""),
        }
        .map_err(|e| e.to_string())?;
        let print = canonical(&Both::<_, prodrome::definitions::Definitions>::of(
            Side::Left(made),
        ));
        let mut replica = replica_of(&self.held)?;
        let answer: Value = serde_json::from_str(&append(&mut replica, &print, None)?)
            .map_err(|e| e.to_string())?;
        let hash = answer["hash"].as_str().ok_or("no name")?.to_owned();
        for object in answer["objects"].as_array().into_iter().flatten() {
            let object: Object =
                serde_json::from_value(object.clone()).map_err(|e| e.to_string())?;
            self.held.insert(object.hash.clone(), object);
        }
        self.own.entry(hash).or_insert_with(|| Own {
            row: <Tasks as viewtree::state::Part>::key(event),
            at: now,
        });
        Ok(())
    }

    /// The tasks as the replica reads them, and where each of the person's own writes stands that the store of
    /// record's last word does not yet include.
    ///
    /// # Errors
    ///
    /// The objects held have no honest reading.
    pub fn known(&self) -> Result<KnownPart<Tasks>, String> {
        let at = At {
            read: BTreeMap::from([("tasks".to_owned(), self.frontier.iter().cloned().collect())]),
            waiting: Vec::new(),
            refused: Vec::new(),
        };
        let writes: Vec<(&String, &Own)> = self.own.iter().collect();
        let pending: BTreeMap<Turn, &str> = writes
            .iter()
            .zip(0..)
            .map(|((hash, _), n)| (Turn(n), hash.as_str()))
            .collect();
        let replica = replica_of(&self.held)?;
        let covered = covers(&replica, Some(&at), &pending)?;
        let refused = refusals(&replica)?;
        let gap = writes
            .iter()
            .zip(0..)
            .filter(|(_, n)| !covered.includes.contains(&Turn(*n)))
            .map(|((hash, own), n)| {
                let gap = if covered.ends.contains(&Turn(n)) {
                    Gap::Refused {
                        words: Hash::new(hash.as_str())
                            .ok()
                            .and_then(|name| refused.get(&name).cloned())
                            .unwrap_or_default(),
                    }
                } else {
                    match self.reach {
                        Reach::Online => Gap::Going,
                        Reach::Offline => Gap::KeptHere,
                    }
                };
                (
                    ObjectKey((*hash).clone()),
                    Unsettled {
                        row: own.row.clone(),
                        at: own.at,
                        gap,
                    },
                )
            })
            .collect();
        Ok(KnownPart {
            value: tasks::read(&replica)?,
            gap,
        })
    }

    /// The objects the store of record has not taken, to send it: the person's own writes that are in no state it
    /// has reported and that it has not refused.
    ///
    /// # Errors
    ///
    /// The objects held have no honest reading.
    pub fn outbox(&self) -> Result<Vec<Object>, String> {
        Ok(self
            .known()?
            .gap
            .iter()
            .filter(|(_, u)| !matches!(u.gap, Gap::Refused { .. }))
            .map(|(key, _)| self.held[&key.0].clone())
            .collect())
    }
}
