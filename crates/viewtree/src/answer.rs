//! What a host answers a program's question with: a body, as text that crosses beside the input,
//! a refusal, or that nobody answered.

use prodrome_json::FromJson;
use serde::Serialize;
use ts_rs::TS;

/// The JSON text of an answer's body, in UTF-8, parsed once by the program that reads it.
#[derive(Debug, Clone, PartialEq, Eq, TS)]
#[ts(type = "Uint8Array")]
pub struct Text(Vec<u8>);

impl Text {
    /// A text the host handed over beside its input (`Hosted::reply`).
    #[must_use]
    pub fn of(text: Vec<u8>) -> Self {
        Text(text)
    }

    /// The text, in UTF-8.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.0
    }

    /// `value` printed, as the host prints a value it made.
    ///
    /// # Panics
    /// `value` does not print as JSON, as a map with keys that are not strings.
    #[must_use]
    pub fn printed(value: &impl Serialize) -> Self {
        Text(serde_json::to_vec(value).expect("an answer prints as JSON"))
    }
}

/// An answer's body lies beside the printed input (`Hosted::reply`), never inside it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, FromJson, Serialize)]
pub enum Beside {}

/// What a person sees while an answer is missing and the server was not reached.
pub const NO_ANSWER: &str = "The answer did not come. Check the connection and try again.";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "type")]
#[ts(concrete(B = Text))]
pub enum Answer<B = Text> {
    Done {
        body: B,
    },
    /// A verdict against the ask: the server's, or the host's own.
    Refused {
        /// In HTTP's numbers: what the server sent, or what a host that refuses by itself means.
        status: u16,
        words: String,
    },
    /// Nobody gave a verdict: no response, or a status of 500 or more.
    Unreached,
}

impl<B> Answer<B> {
    /// The body, or the words to show a person.
    ///
    /// # Errors
    /// The ask was refused, in the refusal's words, or not answered, in [`NO_ANSWER`].
    pub fn body(self) -> Result<B, String> {
        match self {
            Answer::Done { body } => Ok(body),
            Answer::Refused { words, .. } => Err(words),
            Answer::Unreached => Err(NO_ANSWER.to_owned()),
        }
    }
}
