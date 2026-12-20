//! Which of the person's pending writes a reading includes, and which of them it ends.
//!
//! A turn ends when its write landed, or when the box refused it, and the box is not waiting on it.

use std::collections::{BTreeMap, BTreeSet};

use prodrome::dag::Absent;
use prodrome::event::Hash;
use prodrome::schema::Schema;
use prodrome_wasm_exports::Replica;
use prosopon::At;
use viewtree::{Covered, Turn};

/// The pending turns whose write is in the history of the state `at` names, and, of those, the turns whose
/// object `at` no longer lists as waiting at the box: the write has landed. A turn whose object the replica
/// holds refused ends too, in every state, because a refused write is in no history.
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
    pending: &BTreeMap<Turn, &str>,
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
    let refused: BTreeSet<&Hash> = read
        .excluded
        .iter()
        .filter(|out| matches!(out.why, Absent::Refused(_)))
        .map(|out| &out.name)
        .collect();
    let objects: BTreeMap<Turn, Hash> = pending
        .iter()
        .filter_map(|(turn, object)| Some((*turn, Hash::new(*object).ok()?)))
        .collect();
    let includes: BTreeSet<Turn> = objects
        .iter()
        .filter(|(_, object)| seen.contains(object))
        .map(|(turn, _)| *turn)
        .collect();
    Ok(Covered {
        ends: objects
            .iter()
            .filter(|(turn, object)| {
                (includes.contains(turn) || refused.contains(object)) && !waiting.contains(object)
            })
            .map(|(turn, _)| *turn)
            .collect(),
        includes,
    })
}
