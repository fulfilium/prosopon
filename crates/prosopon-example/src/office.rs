//! The example's store of record, kept in the browser page: no server runs behind it. It holds two tasks, takes the
//! texts a page sends and answers with those the page lacks, and with the count of tasks added when the page asks for
//! the reading `added`, and answers a GET of the paths `ADDED_AT` and `HELD_AT` with a count. It refuses every
//! lifecycle write about the second task in its words, which is how the page shows a refusal.

use prodrome::composed::Composed;
use prodrome::event::{EventKind, TodoEvent};
use prodrome::reference::Todo;
use prodrome::schema::both::Both;
use prodrome::schema::side::Side;
use prosopon_store::office::{Asks, Office};
use prosopon_store::proof::Writer;
use prosopon_store::run::Run;

use crate::added::Added;
use crate::tasks::{Event, Tasks, vocabulary};

/// When the seed tasks were written, in ms since 1970: the first moment of 2026 in UTC.
const SEEDED: u64 = 1_767_225_600_000;

/// The name of the store.
const STORE: &str = "example";

/// The task the office refuses every lifecycle write about.
pub const CLOSED: &str = "sign-off";

/// What the office says when it refuses.
pub const WORDS: &str = "Needs a second person";

/// The reading of the count of tasks added, which a page that writes asks for by name.
pub const ADDED: &str = "added";

/// Where the office answers the count of tasks added, for a page that only reads.
pub const ADDED_AT: &str = "/office/added";

/// Where the office answers the count of objects it holds, for a page that only reads.
pub const HELD_AT: &str = "/office/held";

/// The store of record with its two tasks, written by a device that is then forgotten.
///
/// # Errors
///
/// The first objects have no honest print.
pub fn open(run: Run) -> Result<Office<Tasks>, String> {
    let tasks = [
        ("report", "Send the report to Ada"),
        (CLOSED, "Close Ada's account"),
    ]
    .map(|(id, title)| Event::Add {
        id: id.to_owned(),
        title: title.to_owned(),
    });
    let writer = Writer::session(run, "ada", SEEDED)?;
    Ok(Office::<Tasks>::open(&vocabulary()?, writer, STORE, tasks)?
        .judging(closed as Asks<Tasks>)
        .reading::<Added>(ADDED))
}

/// The office's words for a lifecycle write about the closed task.
fn closed(event: &Composed<Todo>) -> Option<String> {
    matches!(
        Both::side(event),
        Side::Left(TodoEvent {
            header,
            kind: EventKind::Completed { .. } | EventKind::Reopened { .. },
        }) if header.todo.to_string() == CLOSED
    )
    .then(|| WORDS.to_owned())
}

/// The JSON body of the answer at `path`: a count.
///
/// # Errors
///
/// The path is not one the office answers, or what the office holds has no honest reading.
pub fn get(office: &Office<Tasks>, path: &str) -> Result<String, String> {
    let count = match path {
        ADDED_AT => office.read::<Added>()?,
        HELD_AT => office
            .frame(&viewtree::replica::Needs::everything())?
            .letter
            .0
            .prints
            .len() as u64,
        other => return Err(format!("no answer at {other}")),
    };
    Ok(count.to_string())
}

#[cfg(target_arch = "wasm32")]
mod browser {
    use prodrome::event::Actor;
    use prosopon_store::office::Office;
    use prosopon_store::server::opening_named;
    use wasm_bindgen::JsError;
    use wasm_bindgen::prelude::wasm_bindgen;

    use crate::tasks::Tasks;

    /// The office before any write, for a program that hears all of it from another.
    #[wasm_bindgen]
    pub fn opening() -> Result<String, JsError> {
        let opening = opening_named::<Tasks>(super::STORE).map_err(|e| JsError::new(&e))?;
        serde_json::to_string(&opening).map_err(|e| JsError::new(&e.to_string()))
    }

    /// The office as the page's script holds it.
    #[wasm_bindgen]
    pub struct ExampleOffice {
        office: Office<Tasks>,
        /// The person who is signed in at the page.
        actor: Actor,
    }

    #[wasm_bindgen]
    impl ExampleOffice {
        #[wasm_bindgen(constructor)]
        pub fn new(run: &str, actor: &str) -> Result<ExampleOffice, JsError> {
            let actor = Actor::new(actor).map_err(|e| JsError::new(&e.to_string()))?;
            let office = run.parse().and_then(super::open);
            let office = office.map_err(|e| JsError::new(&e))?;
            Ok(Self { office, actor })
        }

        /// What the office holds, as the frame, with no reading.
        pub fn frame(&self) -> Result<String, JsError> {
            let frame = self
                .office
                .frame(&viewtree::replica::Needs::everything())
                .map_err(|e| JsError::new(&e))?;
            serde_json::to_string(&frame).map_err(|e| JsError::new(&e.to_string()))
        }

        /// The answer at a path, as the page's JSON.
        pub fn get(&self, path: &str) -> Result<String, JsError> {
            super::get(&self.office, path).map_err(|e| JsError::new(&e))
        }

        /// Takes a page's send and answers it.
        pub fn send(&mut self, body: &str) -> Result<String, JsError> {
            self.office
                .send(&self.actor, body)
                .map_err(|e| JsError::new(&e))
        }
    }
}
