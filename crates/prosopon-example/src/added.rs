//! How many tasks were ever added: the part the server computes. The page never folds the store for it; it keeps
//! the server's newest answer and adds one for each of the person's own adds the answer does not cover. The office
//! folds it.

use prodrome::event::{EventKind, TodoEvent};
use prodrome::schema::side::Side;
use prosopon_store::objects::History;
use prosopon_store::proof::Session;
use prosopon_store::shelf::Folded;
use viewtree::state::{Part, Writers};

use crate::tasks::{Event, Kind, Tasks};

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

/// The server's `f`: every task creation in the history, which has no refused write.
impl Folded<Tasks> for Added {
    fn read(history: &History<'_, Kind, Session>) -> Result<u64, String> {
        let created = history.events()?.filter(|event| {
            matches!(
                event.side(),
                Side::Left(TodoEvent {
                    kind: EventKind::Created { .. },
                    ..
                })
            )
        });
        u64::try_from(created.count()).map_err(|e| e.to_string())
    }
}
