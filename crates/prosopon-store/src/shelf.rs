//! A Prodrome store as a page's tab holds it: every object the device holds, which of them the person wrote, and the
//! heads the store of record has said its history reaches.
//!
//! Two shelves that have heard the same objects and the same heads hold the same, in any order of arrival: both are
//! unions. A write is held at once, and it is settled once it is under the heads.

use std::collections::{BTreeMap, BTreeSet};
use std::marker::PhantomData;

use chrono::DateTime;
use prodrome::event::{Envelope, Hash, canonical_envelope, seal_hash};
use prodrome::genesis::mk_genesis;
use prodrome::literal::Datetime;
use prodrome::registers::Node;
use prodrome::schema::Schema;
use prodrome_json::FromJson;
use prodrome_json::{At as Json, Refused};
use prodrome_wasm_exports::{Opening, Replica, append};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::json;
use viewtree::At;
use viewtree::replica::{Answered, Answers, Folds, Own, Stands, Store};
use viewtree::state::{ObjectKey, Part};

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
    /// The event that `recorded` is the print of: `event(print(e))` is `e`. It is `None` for a record of the schema
    /// that no event of this part prints.
    fn event(recorded: &Self::Kind) -> Option<Self::Event>;
}

/// A part the tab computes from a store of `R`'s schema: `f` over the replica.
pub trait Folded<R: Recorded>: Part<Event = R::Event> {
    /// # Errors
    /// The replica's objects have no honest reading.
    fn read(replica: &Replica<R::Kind>) -> Result<Self::Value, String>;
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

/// What the store of record sends: objects, the heads its history now reaches, and the value of each reading it was
/// asked for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, FromJson)]
pub struct Stored {
    pub objects: Vec<Object>,
    pub heads: Vec<String>,
    #[serde(default)]
    pub values: BTreeMap<String, Valued>,
}

/// A value the server computed, and the heads of the store it computed it at.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, FromJson)]
pub struct Valued {
    pub heads: Vec<String>,
    pub value: Value,
}

/// A JSON value, read whole: which part's value it is, only the part that asked for it knows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Value(pub serde_json::Value);

impl FromJson for Value {
    fn read(at: Json<'_>) -> Result<Self, Refused> {
        use prodrome_json::Number;
        use serde_json::Value as V;
        let Some(at) = at.present() else {
            return Ok(Self(V::Null));
        };
        let value = if let Ok(b) = at.boolean() {
            V::Bool(b)
        } else if let Ok(number) = at.number() {
            match number {
                Number::Unsigned(n) => V::from(n),
                Number::Negative(n) => V::from(n),
                Number::Float(x) => V::from(x),
            }
        } else if let Ok(text) = at.str() {
            V::String(text.to_owned())
        } else if let Ok(items) = at.array() {
            V::Array(
                items
                    .items()
                    .map(|item| item.read::<Self>().map(|v| v.0))
                    .collect::<Result<_, _>>()?,
            )
        } else {
            V::Object(
                at.object()?
                    .members()
                    .map(|(name, item)| Ok((name.str()?.to_owned(), item.read::<Self>()?.0)))
                    .collect::<Result<_, Refused>>()?,
            )
        };
        Ok(Self(value))
    }
}

/// The replica is rebuilt from the objects held whenever it is read, so a shelf is a plain value that clones.
pub struct Shelf<R: Recorded> {
    /// Whose writes these are.
    actor: String,
    /// The wall clock, in ms since 1970, when the page's clock read zero.
    epoch: u64,
    pub(crate) held: BTreeMap<String, Object>,
    frontier: BTreeSet<String>,
    part: PhantomData<fn() -> R>,
}

impl<R: Recorded> Clone for Shelf<R> {
    fn clone(&self) -> Self {
        Self {
            actor: self.actor.clone(),
            epoch: self.epoch,
            held: self.held.clone(),
            frontier: self.frontier.clone(),
            part: PhantomData,
        }
    }
}

/// The store named `store` before any write, in `R`'s schema: every history of the part is written over it.
///
/// # Errors
/// The name has no honest genesis.
pub fn genesis<R: Recorded>(store: &str) -> Result<Stored, String> {
    let genesis: Envelope<R::Kind> =
        Envelope::Genesis(mk_genesis(store, &"0".repeat(32)).map_err(|e| e.to_string())?);
    let hash = seal_hash(&genesis).to_hex();
    Ok(Stored {
        objects: vec![Object {
            hash: hash.clone(),
            text: canonical_envelope(&genesis),
            refused: None,
        }],
        heads: vec![hash],
        values: BTreeMap::new(),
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
    /// A shelf that has heard `opening`. Its writes are `actor`'s, and the page's clock read zero at `epoch` ms
    /// since 1970.
    ///
    /// # Errors
    /// The objects have no honest reading.
    pub fn new(actor: &str, epoch: u64, opening: &Stored) -> Result<Self, String> {
        let mut shelf = Self {
            actor: actor.to_owned(),
            epoch,
            held: BTreeMap::new(),
            frontier: BTreeSet::new(),
            part: PhantomData,
        };
        shelf.join(opening)?;
        Ok(shelf)
    }

    /// The replica of `held`: the rows of the store of record, with what it refused, and this page's writes.
    ///
    /// # Errors
    /// The objects have no honest reading.
    pub fn replica(held: &BTreeMap<String, Object>) -> Result<Replica<R::Kind>, String> {
        let objects: Vec<&Object> = held.values().collect();
        Ok(Replica::at(
            R::vocabulary()?,
            Opening::keeper(&json!(objects).to_string())?,
        ))
    }

    /// The person's writes among the objects held, refused ones too: every event of `actor`, with the reading of
    /// the page's clock at its instant. It is read from the texts, so a write is still theirs after a reload.
    fn written(&self) -> Result<Vec<(Hash, u64, R::Event)>, String> {
        let objects = self
            .held
            .iter()
            .map(|(name, object)| {
                let unjudged = Object {
                    refused: None,
                    ..object.clone()
                };
                (name.clone(), unjudged)
            })
            .collect();
        Ok(Self::replica(&objects)?
            .read()?
            .nodes
            .iter()
            .filter_map(|node| {
                let record = node.event()?;
                let event = (record.actor().as_str() == self.actor)
                    .then(|| R::event(record))
                    .flatten()?;
                Some((*node.name(), self.clock(record.at()), event))
            })
            .collect())
    }

    /// What the page's clock read at `at`, and zero for an instant before the page opened.
    fn clock(&self, at: Datetime) -> u64 {
        let ms = prodrome::fpl::instant_of(at).and_utc().timestamp_millis();
        u64::try_from(ms).map_or(0, |ms| ms.saturating_sub(self.epoch))
    }
}

/// The names of `heads` that are hashes, which are all the shelf ever writes.
fn hashes(heads: &BTreeMap<String, Vec<String>>) -> impl Iterator<Item = Hash> + '_ {
    heads
        .values()
        .flatten()
        .filter_map(|head| Hash::new(head.as_str()).ok())
}

impl<R: Recorded> Store for Shelf<R> {
    type Event = R::Event;
    type Object = Object;
    type Answer = Stored;

    fn seal(&mut self, event: &R::Event, at: u64) -> Result<ObjectKey, String> {
        // The store names an event by what it says, so two taps that say the same thing in the same instant would
        // be one event. Each write is stamped a millisecond after the person's last, at the least.
        let at = self
            .written()?
            .iter()
            .map(|(_, at, _)| *at)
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
        Ok(ObjectKey(hash.to_owned()))
    }

    fn object(&self, key: &ObjectKey) -> Result<Object, String> {
        self.held
            .get(&key.0)
            .cloned()
            .ok_or_else(|| format!("no object {} is held", key.0))
    }

    fn join(&mut self, answer: &Stored) -> Result<(), String> {
        let mut held = self.held.clone();
        for object in &answer.objects {
            let there = held.entry(object.hash.clone()).or_insert_with(|| Object {
                refused: None,
                ..object.clone()
            });
            there.refused = there.refused.take().or_else(|| object.refused.clone());
        }
        Self::replica(&held)?.read()?;
        self.held = held;
        self.frontier.extend(answer.heads.iter().cloned());
        for valued in answer.values.values() {
            self.frontier.extend(valued.heads.iter().cloned());
        }
        Ok(())
    }

    fn own(&self) -> Result<Vec<Own<R::Event>>, String> {
        let refused = refusals(&Self::replica(&self.held)?)?;
        Ok(self
            .written()?
            .into_iter()
            .map(|(name, at, event)| Own {
                key: ObjectKey(name.to_hex()),
                at,
                event,
                stands: match refused.get(&name) {
                    Some(words) => Stands::Refused {
                        words: words.clone(),
                    },
                    None => Stands::Held,
                },
            })
            .collect())
    }

    fn heads(&self) -> Result<BTreeMap<String, Vec<String>>, String> {
        let replica = Self::replica(&self.held)?;
        let read = replica.read()?;
        let rested: BTreeSet<&Hash> = read.nodes.iter().flat_map(Node::parents).collect();
        let tips = read
            .nodes
            .iter()
            .map(Node::name)
            .filter(|name| !rested.contains(name))
            .map(|name| name.to_hex())
            .collect();
        Ok(BTreeMap::from([("store".to_owned(), tips)]))
    }

    fn frontier(&self) -> BTreeMap<String, Vec<String>> {
        BTreeMap::from([("store".to_owned(), self.frontier.iter().cloned().collect())])
    }

    fn under(&self, heads: &BTreeMap<String, Vec<String>>) -> Result<BTreeSet<ObjectKey>, String> {
        let replica = Self::replica(&self.held)?;
        let at = At {
            read: heads.clone(),
            waiting: Vec::new(),
            refused: Vec::new(),
        };
        let own = self
            .written()?
            .iter()
            .map(|(name, ..)| ObjectKey(name.to_hex()))
            .collect();
        Ok(covers(&replica, Some(&at), &own)?.includes)
    }

    fn descends(
        &self,
        new: &BTreeMap<String, Vec<String>>,
        old: &BTreeMap<String, Vec<String>>,
    ) -> Result<bool, String> {
        let replica = Self::replica(&self.held)?;
        let seen = replica.read()?.dag.closure(hashes(new));
        Ok(hashes(old).all(|head| seen.contains(&head)))
    }
}

impl<R: Recorded, P: Folded<R>> Folds<P> for Shelf<R> {
    fn fold(&self) -> Result<P::Value, String> {
        P::read(&Self::replica(&self.held)?)
    }
}

impl<R: Recorded, P: Part<Event = R::Event, Value: DeserializeOwned>> Answers<P> for Shelf<R> {
    fn answered(answer: &Stored, reading: &str) -> Result<Option<Answered<P::Value>>, String> {
        answer
            .values
            .get(reading)
            .map(|valued| {
                let value = serde_json::from_value(valued.value.0.clone())
                    .map_err(|e| format!("{reading}: {e}"))?;
                Ok(Answered::new(
                    BTreeMap::from([("store".to_owned(), valued.heads.clone())]),
                    value,
                ))
            })
            .transpose()
    }
}
