//! Which of the person's pending writes a reading includes, and which of them it ends.
//!
//! A turn ends when its write landed, or when the box refused it, and the box is not waiting on it.

use std::collections::{BTreeMap, BTreeSet};

use prodrome::dag::Absent;
use prodrome::event::Hash;
use prodrome::schema::Schema;
use prodrome_wasm_exports::Replica;
use viewtree::state::ObjectKey;
use viewtree::{At, Covered};

/// Every object the replica holds that is refused, with the words of the refusal: the objects the store of
/// record refused, and every object that rests on one of them. A write over a refused write can never land, so it
/// is refused in the words of the write it rests on.
///
/// # Errors
///
/// The replica's objects have no honest reading.
pub fn refusals<E: Schema>(replica: &Replica<E>) -> Result<BTreeMap<Hash, String>, String> {
    let mut words = BTreeMap::new();
    for out in replica.read()?.excluded {
        if let Absent::Refused(said) = &out.why {
            for name in out.resting.iter().chain([&out.name]) {
                words.entry(*name).or_insert_with(|| said.clone());
            }
        }
    }
    Ok(words)
}

/// The writes that are in the history of the state `at` names, and, of those, the ones
/// `at` no longer lists as waiting at the box: the write has landed. A turn whose object is refused ends
/// too, in every state, because a refused write is in no history: a write the store refused, or one over such a
/// write (see [`refusals`]).
///
/// A reading with no `at` includes nothing, so it is never taken for the person's. A turn's object that is not a
/// name, or that the replica does not hold, is not in any history.
///
/// # Errors
///
/// The replica's objects have no honest reading.
pub fn covers<E: Schema>(
    replica: &Replica<E>,
    at: Option<&At>,
    writes: &BTreeSet<ObjectKey>,
) -> Result<Covered, String> {
    let Some(at) = at else {
        return Ok(Covered::default());
    };
    let read = replica.read()?;
    let seen = read.dag.closure(
        at.read
            .values()
            .flatten()
            .filter_map(|head| Hash::new(head.as_str()).ok()),
    );
    let waiting: BTreeSet<Hash> = at
        .waiting
        .iter()
        .filter_map(|name| Hash::new(name.as_str()).ok())
        .collect();
    let refused = refusals(replica)?;
    let objects: BTreeMap<&ObjectKey, Hash> = writes
        .iter()
        .filter_map(|write| Some((write, Hash::new(write.0.as_str()).ok()?)))
        .collect();
    let includes: BTreeSet<ObjectKey> = objects
        .iter()
        .filter(|(_, object)| seen.contains(object))
        .map(|(write, _)| (*write).clone())
        .collect();
    Ok(Covered {
        ends: objects
            .iter()
            .filter(|(write, object)| {
                (includes.contains(write) || refused.contains_key(object))
                    && !waiting.contains(object)
            })
            .map(|(write, _)| (*write).clone())
            .collect(),
        includes,
    })
}
