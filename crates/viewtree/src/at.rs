//! The state a reading was read at, as the box that served it names it.

use std::collections::{BTreeMap, BTreeSet};

use prodrome_json::FromJson;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::program::{Covered, Turn};

/// The state a reading was read at: the heads of each chain it read, the objects the box still has open, and the
/// objects it turned down.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, FromJson, TS)]
pub struct At {
    pub read: BTreeMap<String, Vec<String>>,
    pub waiting: Vec<String>,
    pub refused: Vec<String>,
}

impl At {
    /// What the state holds of `pending`, when `read` names every object the state holds: a turn's write is
    /// included when its object is named, and the turn ends when the box has had its last word on it, which is to
    /// refuse it or to hold it with nothing open on it. A box with a history to walk tells it from a replica instead
    /// (`prosopon_store::covers`).
    #[must_use]
    pub fn named(&self, pending: &BTreeMap<Turn, &str>) -> Covered {
        let held: BTreeSet<&str> = self.read.values().flatten().map(String::as_str).collect();
        let includes: BTreeSet<Turn> = pending
            .iter()
            .filter(|(_, object)| held.contains(**object))
            .map(|(turn, _)| *turn)
            .collect();
        let ends = pending
            .iter()
            .filter(|(turn, object)| {
                (includes.contains(turn) || self.refused.iter().any(|name| name == **object))
                    && !self.waiting.iter().any(|name| name == **object)
            })
            .map(|(turn, _)| *turn)
            .collect();
        Covered { includes, ends }
    }
}

/// An input that may say the state its reading was read at.
pub trait Frontier {
    fn at(&self) -> Option<&At>;
}
