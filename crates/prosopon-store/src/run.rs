//! [`Run`]: the name of one life of a program.

use std::str::FromStr;

use prodrome::event::Hash;
use prodrome_json::FromJson;
use serde::{Deserialize, Serialize};

/// The name of one run of a program: its life from a start to the end. No other run has it, also when the program starts
/// again over the same store. The letters of one run are numbered, so their reader knows which one is the later.
///
/// Draw 32 random bytes at each start, and do not keep them. The host gives them as 64 lowercase hex digits
/// (`web/src/prosopon/seed.ts`), which is how the name is read and written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, FromJson)]
#[serde(try_from = "String", into = "String")]
pub struct Run(Hash);

impl Run {
    /// The name, as a place in the Prodrome's exchange has it.
    pub(crate) fn name(self) -> Hash {
        self.0
    }
}

impl From<[u8; 32]> for Run {
    fn from(random: [u8; 32]) -> Self {
        Self(Hash::of_digest(random))
    }
}

impl FromStr for Run {
    type Err = String;
    fn from_str(hex: &str) -> Result<Self, String> {
        Hash::new(hex).map(Self).map_err(|e| e.to_string())
    }
}

impl TryFrom<String> for Run {
    type Error = String;
    fn try_from(hex: String) -> Result<Self, String> {
        hex.parse()
    }
}

impl From<Run> for String {
    fn from(run: Run) -> Self {
        run.0.to_hex()
    }
}
