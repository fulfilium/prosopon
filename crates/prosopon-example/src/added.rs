//! How many tasks were ever added: the part the server computes. The page never folds the store for it; it keeps
//! the server's newest answer and adds one for each of the person's own adds the answer does not cover.

use prodrome::event::TodoEvent;
use prodrome::schema::both::Both;
use prodrome::schema::side::Side;
use prodrome_wasm_exports::Replica;
use prosopon_store::covers::refusals;
use viewtree::state::{Part, Writers};

use crate::tasks::{Event, Kind};

pub struct Added;

impl Part for Added {
    type Value = u64;
    type Event = Event;
    type Key = ();
    const WRITERS: Writers = Writers::Commute;

    fn apply(value: &mut u64, event: &Event) {
        match event {
            Event::Add { .. } => *value = value.saturating_add(1),
            Event::Take { .. } | Event::Undo { .. } => {}
        }
    }

    fn key(_: &Event) {}
}

/// The count over what `replica` holds: every task creation the store has not refused.
///
/// # Errors
/// The replica's objects have no honest reading.
pub fn count(replica: &Replica<Kind>) -> Result<u64, String> {
    let refused = refusals(replica)?;
    let read = replica.read()?;
    let created = read.nodes.iter().filter(|node| {
        !refused.contains_key(node.name())
            && matches!(
                node.event().map(Both::side),
                Some(Side::Left(TodoEvent::Created(_)))
            )
    });
    u64::try_from(created.count()).map_err(|e| e.to_string())
}
