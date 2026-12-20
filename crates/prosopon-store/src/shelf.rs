//! A replica of one shared part kept in a Prodrome store: every object the device holds, which of them the person
//! wrote, and the heads the store of record has said its history reaches.
//!
//! Two shelves that have heard the same objects and the same heads read the same value, in any order of arrival:
//! both are unions. A write is read at once, and it is settled once it is under the heads.

use std::collections::{BTreeMap, BTreeSet};

use chrono::DateTime;
use prodrome::event::{Envelope, Hash, canonical_envelope, seal_hash};
use prodrome::genesis::mk_genesis;
use prodrome::literal::Datetime;
use prodrome::schema::Schema;
use prodrome::store::Sender;
use prodrome_json::FromJson;
use prodrome_wasm_exports::{Replica, append};
use serde::{Deserialize, Serialize};
use serde_json::json;
use viewtree::page::Reading;
use viewtree::state::{ObjectKey, Part};
use viewtree::{At, Turn};

use crate::covers::{covers, refusals};

/// A shared part whose events are written in a Prodrome schema.
pub trait Recorded: Part {
    type Kind: Schema;
    /// # Errors
    /// The schema cannot be admitted.
    fn vocabulary() -> Result<<Self::Kind as Schema>::Vocabulary, String>;
    /// The print of `event`, made by `actor` at `at`.
    ///
    /// # Errors
    /// The event has no honest print.
    fn print(event: &Self::Event, at: Datetime, actor: &str) -> Result<String, String>;
    /// # Errors
    /// The replica's objects have no honest reading.
    fn read(replica: &Replica<Self::Kind>) -> Result<Self::Value, String>;
}

/// One object of the store as it travels: its name, its print, and, once the store of record has refused it,
/// the store's words.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, FromJson)]
pub struct Object {
    pub hash: String,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refused: Option<String>,
}

/// What the store of record sends: objects, and the heads its history now reaches.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, FromJson)]
pub struct Stored {
    pub objects: Vec<Object>,
    pub heads: Vec<String>,
}

/// The replica is rebuilt from the objects held whenever it is read, so a shelf is a plain value that clones.
pub struct Shelf<R: Recorded> {
    /// Whose writes these are.
    actor: String,
    /// The wall clock, in ms since 1970, when the page's clock read zero.
    epoch: u64,
    held: BTreeMap<String, Object>,
    own: BTreeMap<String, (R::Key, u64)>,
    frontier: BTreeSet<String>,
}

impl<R: Recorded> Clone for Shelf<R> {
    fn clone(&self) -> Self {
        Self {
            actor: self.actor.clone(),
            epoch: self.epoch,
            held: self.held.clone(),
            own: self.own.clone(),
            frontier: self.frontier.clone(),
        }
    }
}

/// The first object of the store named `store`, in `R`'s schema: every history of the part is written over it.
///
/// # Errors
/// The name has no honest genesis.
pub fn genesis<R: Recorded>(store: &str) -> Result<Object, String> {
    let genesis: Envelope<R::Kind> =
        Envelope::Genesis(mk_genesis(store, &"0".repeat(32)).map_err(|e| e.to_string())?);
    Ok(Object {
        hash: seal_hash(&genesis).to_hex(),
        text: canonical_envelope(&genesis),
        refused: None,
    })
}

/// The instant `ms` after 1970. It is stamped data, and orders nothing.
fn instant(ms: u64) -> Result<Datetime, String> {
    let ms = i64::try_from(ms).map_err(|e| e.to_string())?;
    let when = DateTime::from_timestamp_millis(ms)
        .ok_or("the clock is past the calendar")?
        .naive_utc();
    prodrome::fpl::datetime_of(when).map_err(|e| e.to_string())
}

impl<R: Recorded> Shelf<R> {
    /// A shelf that holds `objects`, such as the store's genesis. Its writes are `actor`'s, and the page's clock
    /// read zero at `epoch` ms since 1970.
    ///
    /// # Errors
    /// The objects have no honest reading.
    pub fn new(actor: &str, epoch: u64, objects: Vec<Object>) -> Result<Self, String> {
        let mut shelf = Self {
            actor: actor.to_owned(),
            epoch,
            held: BTreeMap::new(),
            own: BTreeMap::new(),
            frontier: BTreeSet::new(),
        };
        viewtree::page::Replica::join(
            &mut shelf,
            Stored {
                objects,
                heads: Vec::new(),
            },
        )?;
        Ok(shelf)
    }

    /// The replica of `held`, read as a stranger's objects.
    ///
    /// # Errors
    /// The objects have no honest reading.
    pub fn replica(held: &BTreeMap<String, Object>) -> Result<Replica<R::Kind>, String> {
        let objects: Vec<&Object> = held.values().collect();
        Replica::at(
            R::vocabulary()?,
            &json!(objects).to_string(),
            Sender::Stranger,
        )
    }
}

impl<R: Recorded> viewtree::page::Replica for Shelf<R> {
    type Part = R;
    type Object = Object;
    type Answer = Stored;

    fn seal(&mut self, event: &R::Event, at: u64) -> Result<(), String> {
        // The store names an event by what it says, so two taps that say the same thing in the same instant would
        // be one event. Each write is stamped a millisecond after the person's last, at the least.
        let at = self
            .own
            .values()
            .map(|(_, at)| *at)
            .max()
            .map_or(at, |last| at.max(last + 1));
        let print = R::print(event, instant(self.epoch.saturating_add(at))?, &self.actor)?;
        let mut replica = Self::replica(&self.held)?;
        let answer: serde_json::Value = serde_json::from_str(&append(&mut replica, &print, None)?)
            .map_err(|e| e.to_string())?;
        let hash = answer["hash"].as_str().ok_or("the store named no object")?;
        for object in answer["objects"].as_array().into_iter().flatten() {
            let object: Object =
                serde_json::from_value(object.clone()).map_err(|e| e.to_string())?;
            self.held.insert(object.hash.clone(), object);
        }
        self.own
            .entry(hash.to_owned())
            .or_insert_with(|| (R::key(event), at));
        Ok(())
    }

    fn read(&self) -> Result<Reading<R>, String> {
        let replica = Self::replica(&self.held)?;
        let at = At {
            read: BTreeMap::from([("store".to_owned(), self.frontier.iter().cloned().collect())]),
            waiting: Vec::new(),
            refused: Vec::new(),
        };
        let names: BTreeMap<Turn, &str> = (0..)
            .map(Turn)
            .zip(self.own.keys().map(String::as_str))
            .collect();
        let covered = covers(&replica, Some(&at), &names)?;
        let refused = refusals(&replica)?;
        Ok(Reading {
            value: R::read(&replica)?,
            own: self
                .own
                .iter()
                .map(|(name, own)| (ObjectKey(name.clone()), own.clone()))
                .collect(),
            settled: covered
                .includes
                .iter()
                .filter_map(|turn| Some(ObjectKey((*names.get(turn)?).to_owned())))
                .collect(),
            refused: names
                .values()
                .filter_map(|name| {
                    let words = refused.get(&Hash::new(*name).ok()?)?;
                    Some((ObjectKey((*name).to_owned()), words.clone()))
                })
                .collect(),
        })
    }

    fn object(&self, key: &ObjectKey) -> Result<Object, String> {
        self.held
            .get(&key.0)
            .cloned()
            .ok_or_else(|| format!("no object {} is held", key.0))
    }

    fn join(&mut self, answer: Stored) -> Result<(), String> {
        let mut held = self.held.clone();
        for object in answer.objects {
            let there = held.entry(object.hash.clone()).or_insert_with(|| Object {
                refused: None,
                ..object.clone()
            });
            there.refused = there.refused.take().or(object.refused);
        }
        Self::replica(&held)?.read()?;
        self.held = held;
        self.frontier.extend(answer.heads);
        Ok(())
    }
}
