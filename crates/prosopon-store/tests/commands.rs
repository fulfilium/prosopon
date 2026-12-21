//! A shelf of commands: the page's own commands wait `Held` until the door's answer names them, a refused one reads
//! `Refused` in the door's words, and one is settled exactly when the answer's heads name it. A tally the door computed
//! reads at the heads it names, with the commands those heads do not cover applied over it.

use std::collections::BTreeMap;

use proptest::prelude::*;
use prosopon_store::history::Commands;
use prosopon_store::shelf::{Object, Shelf, Stored, Value, Valued};
use serde::Serialize;
use viewtree::laws::lens;
use viewtree::replica::{Computes, Stands, Store as _, Writes};
use viewtree::state::{ObjectKey, Part, Writers};

/// A row to mark.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
struct Mark(u8);

/// How many marks stand. The door computes it.
struct Tally;

impl Part for Tally {
    type Value = u64;
    type Event = Mark;
    type Key = ();
    const WRITERS: Writers = Writers::Commute;
    fn apply(value: &mut u64, _: &Mark) {
        *value += 1;
    }
    fn key(_: &Mark) {}
}

type Marks = Shelf<Commands<Mark>>;

const READING: &str = "tally";
const NO: &str = "No such row.";
const REFUSED_FROM: u8 = 200;

/// The door performs each command it is sent, but a mark on a row at or past [`REFUSED_FROM`], which it refuses.
#[derive(Default)]
struct Door {
    performed: Vec<String>,
    refused: BTreeMap<String, String>,
}

impl Door {
    fn take(&mut self, sent: &[Object]) {
        for object in sent {
            let row: u8 = serde_json::from_str(&object.text).expect("a mark prints as its row");
            if row >= REFUSED_FROM {
                self.refused.insert(object.hash.clone(), NO.to_owned());
            } else if !self.performed.contains(&object.hash) {
                self.performed.push(object.hash.clone());
            }
        }
    }

    /// The door's answer: its heads, its refusals, and the tally over the first `cut` commands it performed.
    fn answer(&self, sent: &[Object], cut: usize) -> Stored {
        let at = &self.performed[..cut.min(self.performed.len())];
        Stored {
            objects: sent
                .iter()
                .filter_map(|object| {
                    Some(Object {
                        refused: Some(self.refused.get(&object.hash)?.clone()),
                        ..object.clone()
                    })
                })
                .collect(),
            heads: self.performed.clone(),
            values: BTreeMap::from([(
                READING.to_owned(),
                Valued {
                    heads: at.to_vec(),
                    value: Value(at.len().into()),
                },
            )]),
        }
    }
}

fn count(shelf: &Marks) -> Result<u64, String> {
    Ok(shelf.heads()?["store"].len() as u64)
}

proptest! {
    /// A command is `Held` and unsettled until an answer names it. Then it is settled if the door performed it, and
    /// `Refused` in the door's words if it refused it. The tally reads the same whichever of the door's states it
    /// was computed at.
    #[test]
    fn a_command_is_held_then_settled_or_refused(
        rows in prop::collection::vec(any::<u8>(), 0..6),
        taken in 0usize..7,
        cut in 0usize..7,
        mark in any::<u8>(),
    ) {
        let mut shelf = Marks::new("ada", 0, Vec::new()).expect("an empty shelf reads");
        let mut computes = Computes::<Marks, Tally>::server(READING);
        for row in &rows {
            shelf.seal(&Mark(*row), 0).expect("a command seals");
        }
        let writes = Writes::of(&shelf).expect("the shelf reads");
        let outbox = writes.outbox(&shelf).expect("the shelf holds its commands");
        prop_assert_eq!(outbox.len(), rows.len(), "nothing is settled before an answer");
        prop_assert!(shelf.own().expect("own").iter().all(|own| own.stands == Stands::Held));

        let sent: Vec<Object> = outbox.into_iter().take(taken).collect();
        let mut door = Door::default();
        door.take(&sent);
        let answer = door.answer(&sent, cut);
        shelf.join(&answer).expect("the answer joins");
        computes.heard(&shelf, &answer).expect("the tally reads");

        let read = computes
            .read(&shelf, &Writes::of(&shelf).expect("the shelf reads"))
            .expect("the shelf reads");
        let own = shelf.own().expect("own");
        let sent_keys: Vec<ObjectKey> = sent.iter().map(|object| ObjectKey(object.hash.clone())).collect();
        for write in &own {
            let was_sent = sent_keys.contains(&write.key);
            let refused = was_sent && write.event.0 >= REFUSED_FROM;
            let settled = was_sent && !refused;
            prop_assert_eq!(read.own.contains_key(&write.key), !settled, "settled exactly when named");
            prop_assert_eq!(
                read.refused.get(&write.key).map(String::as_str),
                refused.then_some(NO),
            );
            prop_assert_eq!(
                &write.stands,
                &if refused { Stands::Refused { words: NO.to_owned() } } else { Stands::Held },
            );
        }
        let standing = own
            .iter()
            .filter(|write| !sent_keys.contains(&write.key) || write.event.0 < REFUSED_FROM)
            .count() as u64;
        prop_assert_eq!(read.value, standing, "the tally is the same at any cut of the door's history");

        prop_assert_eq!(lens::<_, Tally>(&shelf, count, &Mark(mark)), Ok(()));
    }
}
