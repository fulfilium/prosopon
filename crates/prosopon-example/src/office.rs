//! The example's store of record, kept in the browser page: no server runs behind it. It holds two tasks, takes the
//! objects a person's page sends and answers with everything it holds. It refuses every write about the second task
//! with its words, which is how the page shows a refusal.

use std::collections::BTreeMap;

use prosopon_store::shelf::{Object, Shelf, genesis};
use prosopon_store::tasks::Event;

use crate::task::{Frame, Sent};

/// The task the office refuses every write about.
pub const CLOSED: &str = "sign-off";

/// What the office says when it refuses.
pub const WORDS: &str = "Needs a second person";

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
        let first = genesis("example")?;
        let mut seed = Shelf::empty();
        seed.join(vec![first.clone()], vec![first.hash.clone()])?;
        for (id, title) in [
            ("report", "Send the report to Ada"),
            (CLOSED, "Close Ada's account"),
        ] {
            seed.write(
                &Event::Add {
                    id: id.to_owned(),
                    title: title.to_owned(),
                },
                0,
            )?;
        }
        let mut office = Self {
            objects: BTreeMap::from([(first.hash.clone(), first)]),
        };
        office.receive(seed.outbox()?);
        Ok(office)
    }

    /// Takes the objects a page sent. A write about the closed task is refused, whatever it says, unless it only
    /// creates the task.
    pub fn receive(&mut self, sent: Vec<Object>) {
        for object in sent {
            let refused = (object.text.contains(CLOSED) && !object.text.contains("Created"))
                .then(|| WORDS.to_owned());
            self.objects
                .entry(object.hash.clone())
                .or_insert(Object { refused, ..object });
        }
    }

    /// Everything the office holds, and the heads of what it took.
    #[must_use]
    pub fn frame(&self) -> Frame {
        Frame {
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

        /// What the office holds, as the stream's frame.
        pub fn frame(&self) -> Result<String, JsError> {
            self.0.frame_json().map_err(|e| JsError::new(&e))
        }

        /// Takes a page's send and answers with the frame.
        pub fn send(&mut self, body: &str) -> Result<String, JsError> {
            self.0.send(body).map_err(|e| JsError::new(&e))
        }
    }
}
