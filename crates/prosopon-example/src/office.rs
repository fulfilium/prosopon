//! The example's store of record, kept in the browser page: no server runs behind it. It holds two tasks, takes the
//! objects a page sends and answers with everything it holds, and with the count of tasks added when the page asks
//! for the reading `added`, and answers a GET of the paths `ADDED_AT` and `HELD_AT` with a count. It refuses every lifecycle write about the second task in its
//! words, which is how the page shows a refusal.

use std::collections::{BTreeMap, BTreeSet, btree_map::Entry};

use prodrome::event::{Hash, TodoEvent};
use prodrome::schema::both::Both;
use prodrome::schema::side::Side;
use prosopon_store::covers::refusals;
use prosopon_store::shelf::{Folded as _, Object, Shelf, Stored, Value, Valued, genesis};
use serde::Deserialize;
use viewtree::replica::Store as _;

use crate::added::Added;
use crate::tasks::{Event, Tasks};

/// When the seed tasks were written, in ms since 1970: the first moment of 2026 in UTC.
const SEEDED: u64 = 1_767_225_600_000;

/// The task the office refuses every lifecycle write about.
pub const CLOSED: &str = "sign-off";

/// What the office says when it refuses.
pub const WORDS: &str = "Needs a second person";

/// What a page sends the office: its writes, and the readings it asks for.
#[derive(Debug, Deserialize)]
pub struct Sent {
    pub objects: Vec<Object>,
    pub readings: Vec<String>,
}

/// The reading of the count of tasks added, which a page that writes asks for by name.
pub const ADDED: &str = "added";

/// Where the office answers the count of tasks added, for a page that only reads.
pub const ADDED_AT: &str = "/office/added";

/// Where the office answers the count of objects it holds, for a page that only reads.
pub const HELD_AT: &str = "/office/held";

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

    /// Everything the office holds, the heads of what it took, and the value of each reading asked for that it
    /// computes, at those heads.
    ///
    /// # Errors
    /// What the office holds has no honest reading.
    pub fn frame(&self, readings: &[String]) -> Result<Stored, String> {
        let mut values = BTreeMap::new();
        if readings.iter().any(|reading| reading == ADDED) {
            values.insert(
                ADDED.to_owned(),
                Valued {
                    heads: self.heads.clone(),
                    value: Value(self.added()?.into()),
                },
            );
        }
        Ok(Stored {
            objects: self.objects.values().cloned().collect(),
            heads: self.heads.clone(),
            values,
        })
    }

    fn added(&self) -> Result<u64, String> {
        Added::read(&Shelf::<Tasks>::replica(&self.objects)?)
    }

    /// The JSON body of the answer at `path`: a count.
    ///
    /// # Errors
    ///
    /// The path is not one the office answers, or what the office holds has no honest reading.
    pub fn get(&self, path: &str) -> Result<String, String> {
        let count = match path {
            ADDED_AT => self.added()?,
            HELD_AT => self.objects.len() as u64,
            other => return Err(format!("no answer at {other}")),
        };
        Ok(count.to_string())
    }

    /// Takes the body of a page's send and answers with the frame, both as the page's JSON.
    ///
    /// # Errors
    ///
    /// The body is not a send.
    pub fn send(&mut self, body: &str) -> Result<String, String> {
        let Sent { objects, readings } = serde_json::from_str(body).map_err(|e| e.to_string())?;
        self.receive(objects)?;
        self.frame_json(&readings)
    }

    /// The frame as the page reads it, with the readings asked for.
    ///
    /// # Errors
    ///
    /// The frame has no print.
    pub fn frame_json(&self, readings: &[String]) -> Result<String, String> {
        serde_json::to_string(&self.frame(readings)?).map_err(|e| e.to_string())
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

        /// What the office holds, as the frame, with no reading.
        pub fn frame(&self) -> Result<String, JsError> {
            self.0.frame_json(&[]).map_err(|e| JsError::new(&e))
        }

        /// The answer at a path, as the page's JSON.
        pub fn get(&self, path: &str) -> Result<String, JsError> {
            self.0.get(path).map_err(|e| JsError::new(&e))
        }

        /// Takes a page's send and answers with the frame.
        pub fn send(&mut self, body: &str) -> Result<String, JsError> {
            self.0.send(body).map_err(|e| JsError::new(&e))
        }
    }
}
