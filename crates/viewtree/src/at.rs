//! The state a reading was read at, as the box that served it names it.

use std::collections::{BTreeMap, BTreeSet};

use prodrome_json::FromJson;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::program::{Covered, Whose};
use crate::state::ObjectKey;

/// The state a reading was read at: the heads of each chain it read, the objects the box still has open, and the
/// objects it turned down.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, FromJson, TS)]
pub struct At {
    pub read: BTreeMap<String, Vec<String>>,
    pub waiting: Vec<String>,
    pub refused: Vec<String>,
}

impl At {
    /// What the state holds of `writes`, when `read` names every object of them the state holds: a write is included
    /// when its object is named, and it ends when the box has had its last word on it, which is to refuse it or to
    /// hold it with nothing open on it. A refused write is in no state, so it is ended and never included. Heads alone
    /// do not name a write another stands on: a host with a replica of the history tells that from it
    /// (`prosopon_store::covers`), and one without asks the box by name.
    #[must_use]
    pub fn named(&self, writes: &BTreeSet<ObjectKey>) -> Covered {
        let held: BTreeSet<&str> = self.read.values().flatten().map(String::as_str).collect();
        let includes: BTreeSet<ObjectKey> = writes
            .iter()
            .filter(|write| held.contains(write.0.as_str()))
            .cloned()
            .collect();
        let ends = writes
            .iter()
            .filter(|write| {
                (includes.contains(write) || self.refused.contains(&write.0))
                    && !self.waiting.contains(&write.0)
            })
            .cloned()
            .collect();
        Covered { includes, ends }
    }
}

/// What a message says about the state it was read at.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum ReadAt {
    /// The source has read nothing yet, so the message is no reading: the source has not loaded.
    Unread,
    /// The message does not say.
    #[default]
    Unsaid,
    /// A state, and who made what changed in it since the last message of its source.
    State { at: At, whose: Whose },
    /// A state that is the person's own: made only by their writes, on this page or another of theirs, or by their moves of
    /// the address, or told by their device about its screen. So the message is the person's.
    Own,
    /// What others made: a reading, also when it is the first message of its source, so it is never a page's load.
    News,
}

impl ReadAt {
    /// What `whose` changed, as read.
    ///
    /// `at` is the state it was read at, if the box that answered names one.
    #[must_use]
    pub fn reading(at: Option<At>, whose: Whose) -> Self {
        match (at, whose) {
            (Some(at), whose) => Self::State { at, whose },
            (None, Whose::Person) => Self::Own,
            (None, Whose::Outside) => Self::Unsaid,
        }
    }
}

/// An input or a reply that says what it was read at.
pub trait Frontier {
    fn at(&self) -> ReadAt;
}
