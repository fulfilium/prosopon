//! The example's store of record, kept in the browser page: no server runs behind it. It holds two tasks, takes the
//! objects a page sends and answers with everything it holds. It refuses every write about the second task in its
//! words, which is how the page shows a refusal.

use std::collections::BTreeMap;

use prosopon_store::shelf::{Object, Shelf, Stored, genesis};
use serde::Deserialize;
use viewtree::page::Replica as _;

use crate::tasks::{Event, Tasks};

/// When the seed tasks were written, in ms since 1970: the first moment of 2026 in UTC.
const SEEDED: u64 = 1_767_225_600_000;

/// The task the office refuses every write about.
pub const CLOSED: &str = "sign-off";

/// What the office says when it refuses.
pub const WORDS: &str = "Needs a second person";

/// What a page sends the office.
#[derive(Debug, Deserialize)]
pub struct Sent {
    pub objects: Vec<Object>,
}

/// The words the office refuses a write in: every write about `closed`, whatever it says, unless it only creates
/// the task.
#[must_use]
pub fn refuses_closed(closed: &str, words: &str, object: &Object) -> Option<String> {
    (object.text.contains(closed) && !object.text.contains("Created")).then(|| words.to_owned())
}

/// A store of record takes `sent` into `held`. A write that `refuses` is held refused, in the words it gives. A write
/// over a refused write is not taken at all, and is not refused by name either: the store says nothing of it, so
/// the page must read it as refused from the write it rests on.
pub fn take(
    held: &mut BTreeMap<String, Object>,
    sent: Vec<Object>,
    refuses: &dyn Fn(&Object) -> Option<String>,
) {
    let mut fresh = Vec::new();
    for object in sent {
        if !held.contains_key(&object.hash) {
            fresh.push(object.hash.clone());
            let words = refuses(&object);
            held.insert(
                object.hash.clone(),
                Object {
                    refused: words,
                    ..object
                },
            );
        }
    }
    // Drop what was just taken and rests on a refused write, until none is left. Objects of one send come in no
    // order, so a grandchild can be seen before its parent is known to rest on a refusal.
    loop {
        let barred: Vec<String> = held
            .values()
            .filter(|o| o.refused.is_some())
            .map(|o| o.hash.clone())
            .collect();
        let over: Vec<String> = fresh
            .iter()
            .filter(|h| {
                held.get(*h).is_some_and(|o| {
                    o.refused.is_none() && barred.iter().any(|r| o.text.contains(r.as_str()))
                })
            })
            .cloned()
            .collect();
        if over.is_empty() {
            break;
        }
        for hash in over {
            held.remove(&hash);
        }
    }
}

/// The store of record: every object it was sent, and the words of each it refused.
pub struct Office {
    objects: BTreeMap<String, Object>,
}

impl Office {
    /// A store with a genesis and the two tasks, written by a device that is then forgotten.
    ///
    /// # Errors
    ///
    /// The first objects have no honest print.
    pub fn open() -> Result<Self, String> {
        let first = genesis::<Tasks>("example")?;
        let mut seed = Shelf::<Tasks>::new("ada", SEEDED, vec![first.clone()])?;
        for (id, title) in [
            ("report", "Send the report to Ada"),
            (CLOSED, "Close Ada's account"),
        ] {
            seed.seal(
                &Event::Add {
                    id: id.to_owned(),
                    title: title.to_owned(),
                },
                0,
            )?;
        }
        let written = seed
            .read()?
            .own
            .keys()
            .map(|key| seed.object(key))
            .collect::<Result<Vec<_>, _>>()?;
        let mut office = Self {
            objects: BTreeMap::from([(first.hash.clone(), first)]),
        };
        office.receive(written);
        Ok(office)
    }

    /// Takes the objects a page sent. A write about the closed task is refused, whatever it says, unless it only
    /// creates the task.
    pub fn receive(&mut self, sent: Vec<Object>) {
        take(&mut self.objects, sent, &|o| {
            refuses_closed(CLOSED, WORDS, o)
        });
    }

    /// Everything the office holds, and the heads of what it took.
    #[must_use]
    pub fn frame(&self) -> Stored {
        Stored {
            objects: self.objects.values().cloned().collect(),
            heads: self
                .objects
                .values()
                .filter(|o| o.refused.is_none())
                .map(|o| o.hash.clone())
                .collect(),
        }
    }

    /// Takes the body of a page's send and answers with the frame, both as the page's JSON.
    ///
    /// # Errors
    ///
    /// The body is not a send.
    pub fn send(&mut self, body: &str) -> Result<String, String> {
        let Sent { objects } = serde_json::from_str(body).map_err(|e| e.to_string())?;
        self.receive(objects);
        self.frame_json()
    }

    /// The frame as the page reads it.
    ///
    /// # Errors
    ///
    /// The frame has no print.
    pub fn frame_json(&self) -> Result<String, String> {
        serde_json::to_string(&self.frame()).map_err(|e| e.to_string())
    }
}

#[cfg(target_arch = "wasm32")]
mod browser {
    use wasm_bindgen::JsError;
    use wasm_bindgen::prelude::wasm_bindgen;

    /// The office as the page's script holds it.
    #[wasm_bindgen]
    pub struct ExampleOffice(super::Office);

    #[wasm_bindgen]
    impl ExampleOffice {
        #[wasm_bindgen(constructor)]
        pub fn new() -> Result<ExampleOffice, JsError> {
            super::Office::open()
                .map(Self)
                .map_err(|e| JsError::new(&e))
        }

        /// What the office holds, as the frame.
        pub fn frame(&self) -> Result<String, JsError> {
            self.0.frame_json().map_err(|e| JsError::new(&e))
        }

        /// Takes a page's send and answers with the frame.
        pub fn send(&mut self, body: &str) -> Result<String, JsError> {
            self.0.send(body).map_err(|e| JsError::new(&e))
        }
    }
}
