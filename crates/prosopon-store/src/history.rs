//! What a shelf needs to know about the objects it holds: how an own write becomes objects, which objects the store of
//! record refused, and which objects a set of heads names. A shelf holds the rest the same for every history.
//!
//! A history is a function of the objects held. [`Recorded`] parts are read as a Prodrome replica, whose heads name an
//! object and everything it rests on. [`Commands`] are not: the server performs or refuses each one on its own, and its
//! heads name the commands it has performed, with nothing behind them.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Debug;
use std::marker::PhantomData;

use chrono::DateTime;
use prodrome::event::Hash;
use prodrome::literal::Datetime;
use prodrome::registers::Node;
use prodrome::store::Sender;
use prodrome_wasm_exports::{Replica, append};
use prosopon::Never;
use serde::Serialize;
use serde_json::json;

use crate::covers::refusals;
use crate::shelf::{Object, Recorded};

/// What an own write sealed: its name, and the objects it added to what was held.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sealed {
    pub key: String,
    pub objects: Vec<Object>,
}

/// How a set of objects, named by hash, is a history.
pub trait History {
    /// A write as the page makes it.
    type Event: Clone + PartialEq + Debug;

    /// `event`, written by `actor` at `ms` after 1970. Two different writes have different keys: the same actor,
    /// instant and event keep one key when resent, and any difference in the three gives another.
    ///
    /// # Errors
    /// The event has no honest write over `held`.
    fn seal(
        held: &BTreeMap<String, Object>,
        event: &Self::Event,
        ms: u64,
        actor: &str,
    ) -> Result<Sealed, String>;

    /// # Errors
    /// `held` has no honest reading.
    fn admits(held: &BTreeMap<String, Object>) -> Result<(), String>;

    /// The name of each object that the store of record refused, or that rests on one it refused, with its words.
    ///
    /// # Errors
    /// `held` has no honest reading.
    fn refused(held: &BTreeMap<String, Object>) -> Result<BTreeMap<String, String>, String>;

    /// The names that no held object rests on and that the store has not refused.
    ///
    /// # Errors
    /// `held` has no honest reading.
    fn tips(held: &BTreeMap<String, Object>) -> Result<BTreeSet<String>, String>;

    /// The heads, and everything they rest on. A head `held` lacks is in the result.
    ///
    /// # Errors
    /// `held` has no honest reading.
    fn reaches(
        held: &BTreeMap<String, Object>,
        heads: &BTreeSet<String>,
    ) -> Result<BTreeSet<String>, String>;
}

/// The instant `ms` after 1970. It is stamped data, and orders nothing.
fn instant(ms: u64) -> Result<Datetime, String> {
    let ms = i64::try_from(ms).map_err(|e| e.to_string())?;
    let when = DateTime::from_timestamp_millis(ms)
        .ok_or("the clock is past the calendar")?
        .naive_utc();
    prodrome::fpl::datetime_of(when).map_err(|e| e.to_string())
}

/// The replica of `held`, read as a stranger's objects.
pub(crate) fn replica<R: Recorded>(
    held: &BTreeMap<String, Object>,
) -> Result<Replica<R::Kind>, String> {
    let objects: Vec<&Object> = held.values().collect();
    Replica::at(
        R::vocabulary()?,
        &json!(objects).to_string(),
        Sender::Stranger,
    )
}

/// The names of `heads` that are hashes, which are all a Prodrome shelf ever writes.
fn hashes(heads: &BTreeSet<String>) -> impl Iterator<Item = Hash> + '_ {
    heads
        .iter()
        .filter_map(|head| Hash::new(head.as_str()).ok())
}

impl<R: Recorded> History for R {
    type Event = R::Event;

    fn seal(
        held: &BTreeMap<String, Object>,
        event: &R::Event,
        ms: u64,
        actor: &str,
    ) -> Result<Sealed, String> {
        let print = R::print(event, instant(ms)?, actor)?;
        let mut replica = replica::<R>(held)?;
        let answer: serde_json::Value = serde_json::from_str(&append(&mut replica, &print, None)?)
            .map_err(|e| e.to_string())?;
        let key = answer["hash"].as_str().ok_or("the store named no object")?;
        let objects = answer["objects"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|object| serde_json::from_value(object.clone()).map_err(|e| e.to_string()))
            .collect::<Result<_, _>>()?;
        Ok(Sealed {
            key: key.to_owned(),
            objects,
        })
    }

    fn admits(held: &BTreeMap<String, Object>) -> Result<(), String> {
        replica::<R>(held)?.read().map(drop)
    }

    fn refused(held: &BTreeMap<String, Object>) -> Result<BTreeMap<String, String>, String> {
        Ok(refusals(&replica::<R>(held)?)?
            .into_iter()
            .map(|(name, words)| (name.to_hex(), words))
            .collect())
    }

    fn tips(held: &BTreeMap<String, Object>) -> Result<BTreeSet<String>, String> {
        let replica = replica::<R>(held)?;
        let read = replica.read()?;
        let rested: BTreeSet<&Hash> = read.nodes.iter().flat_map(Node::parents).collect();
        Ok(read
            .nodes
            .iter()
            .map(Node::name)
            .filter(|name| !rested.contains(name))
            .map(|name| name.to_hex())
            .collect())
    }

    fn reaches(
        held: &BTreeMap<String, Object>,
        heads: &BTreeSet<String>,
    ) -> Result<BTreeSet<String>, String> {
        let replica = replica::<R>(held)?;
        let read = replica.read()?;
        Ok(read
            .dag
            .closure(hashes(heads))
            .into_iter()
            .map(Hash::to_hex)
            .collect())
    }
}

/// The page's own commands as the shelf's events: an object is a command printed as JSON, named by who sent it and
/// when, and it rests on nothing. The server performs it or refuses it in words. The tab folds nothing.
///
/// It is a name for the history and has no value.
pub struct Commands<C>(Never, PhantomData<fn() -> C>);

impl<C: Clone + PartialEq + Debug + Serialize> History for Commands<C> {
    type Event = C;

    fn seal(
        _: &BTreeMap<String, Object>,
        command: &C,
        ms: u64,
        actor: &str,
    ) -> Result<Sealed, String> {
        let text = serde_json::to_string(command).map_err(|e| e.to_string())?;
        // The name is the hash of actor, instant and printed command, so two shelves of one actor that seal
        // different commands in one millisecond never share a name, and a resend keeps its own.
        let name = serde_json::to_vec(&json!([actor, ms, text])).map_err(|e| e.to_string())?;
        let object = Object {
            hash: Hash::of_bytes(&name).to_hex(),
            text,
            refused: None,
        };
        Ok(Sealed {
            key: object.hash.clone(),
            objects: vec![object],
        })
    }

    fn admits(_: &BTreeMap<String, Object>) -> Result<(), String> {
        Ok(())
    }

    fn refused(held: &BTreeMap<String, Object>) -> Result<BTreeMap<String, String>, String> {
        Ok(held
            .values()
            .filter_map(|object| Some((object.hash.clone(), object.refused.clone()?)))
            .collect())
    }

    fn tips(held: &BTreeMap<String, Object>) -> Result<BTreeSet<String>, String> {
        Ok(held
            .values()
            .filter(|object| object.refused.is_none())
            .map(|object| object.hash.clone())
            .collect())
    }

    fn reaches(
        _: &BTreeMap<String, Object>,
        heads: &BTreeSet<String>,
    ) -> Result<BTreeSet<String>, String> {
        Ok(heads.clone())
    }
}
