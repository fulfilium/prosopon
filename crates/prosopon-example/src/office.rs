//! The example's store of record, kept in the browser page: no server runs behind it. It holds two tasks, takes the
//! objects a page sends and answers with everything it holds. It refuses every lifecycle write about the second task in its
//! words, which is how the page shows a refusal.

use std::collections::{BTreeMap, BTreeSet, btree_map::Entry};

use prodrome::event::{Hash, TodoEvent};
use prodrome::schema::both::Both;
use prodrome::schema::side::Side;
use prosopon_store::covers::refusals;
use prosopon_store::shelf::{Object, Shelf, Stored, genesis};
use serde::Deserialize;
use viewtree::replica::Store as _;

use crate::tasks::{Event, Tasks};

/// When the seed tasks were written, in ms since 1970: the first moment of 2026 in UTC.
const SEEDED: u64 = 1_767_225_600_000;

/// The task the office refuses every lifecycle write about.
pub const CLOSED: &str = "sign-off";

/// What the office says when it refuses.
pub const WORDS: &str = "Needs a second person";

/// What a page sends the office: its writes. The office computes no reading.
#[derive(Debug, Deserialize)]
pub struct Sent {
    pub objects: Vec<Object>,
}

/// The store of record: every object it was sent, and the words of each it refused.
pub struct Office {
    objects: BTreeMap<String, Object>,
    heads: Vec<String>,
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
            .own()?
            .iter()
            .map(|own| seed.object(&own.key))
            .collect::<Result<Vec<_>, _>>()?;
        let mut office = Self {
            objects: BTreeMap::from([(first.hash.clone(), first)]),
            heads: Vec::new(),
        };
        office.receive(written)?;
        Ok(office)
    }

    /// Takes the objects a page sent. A lifecycle write about the closed task is held refused, in the office's words.
    /// A write over a refused write is held as it came: the page reads it as refused from the write it rests on.
    ///
    /// # Errors
    ///
    /// The objects held and sent have no honest reading.
    pub fn receive(&mut self, sent: Vec<Object>) -> Result<(), String> {
        let mut all = self.objects.clone();
        let mut fresh = BTreeSet::new();
        for object in sent {
            if let Entry::Vacant(room) = all.entry(object.hash.clone()) {
                fresh.insert(object.hash.clone());
                room.insert(Object {
                    refused: None,
                    ..object
                });
            }
        }
        let closed: BTreeSet<Hash> = Shelf::<Tasks>::replica(&all)?
            .read()?
            .nodes
            .iter()
            .filter(|node| {
                matches!(
                    node.event().map(Both::side),
                    Some(Side::Left(TodoEvent::Completed(l) | TodoEvent::Reopened(l)))
                        if l.todo.to_string() == CLOSED
                )
            })
            .map(|node| *node.name())
            .collect();
        for hash in &fresh {
            if Hash::new(hash.as_str()).is_ok_and(|name| closed.contains(&name))
                && let Some(object) = all.get_mut(hash)
            {
                object.refused = Some(WORDS.to_owned());
            }
        }
        let refused = refusals(&Shelf::<Tasks>::replica(&all)?)?;
        self.heads = all
            .keys()
            .filter(|hash| Hash::new(hash.as_str()).is_ok_and(|name| !refused.contains_key(&name)))
            .cloned()
            .collect();
        self.objects = all;
        Ok(())
    }

    /// Everything the office holds, and the heads of what it took.
    #[must_use]
    pub fn frame(&self) -> Stored {
        Stored {
            objects: self.objects.values().cloned().collect(),
            heads: self.heads.clone(),
            values: BTreeMap::new(),
        }
    }

    /// Takes the body of a page's send and answers with the frame, both as the page's JSON.
    ///
    /// # Errors
    ///
    /// The body is not a send.
    pub fn send(&mut self, body: &str) -> Result<String, String> {
        let Sent { objects } = serde_json::from_str(body).map_err(|e| e.to_string())?;
        self.receive(objects)?;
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
