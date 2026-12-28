//! What a page and the thread that holds its store say to each other (`prosopon_store::thread`).

use prodrome_json::FromJson;
use serde::Serialize;
use ts_rs::TS;
use viewtree::asks::{Answerable, Answerer};
use viewtree::{Answer, Frontier, ReadAt};

/// A letter of one page that waits for its answer, as the page's host names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, FromJson, TS)]
pub struct Letter(pub u32);

/// A page posted a letter. Its text crosses beside this.
#[derive(Debug, FromJson, TS)]
#[serde(tag = "type")]
pub enum Asked {
    Asked { letter: Letter },
}

/// A page waits for the answer to a letter no more.
#[derive(Debug, FromJson, TS)]
#[serde(tag = "type")]
pub enum LetGo {
    LetGo { letter: Letter },
}

/// The answer to a letter, which the thread gives in the server's place.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(concrete(B = String))]
pub struct Answered<B = String> {
    pub letter: Letter,
    #[ts(type = "Exclude<Answer, { type: \"Done\" }> | { type: \"Done\", body: string }")]
    pub answer: Answer<B>,
}

impl<B> Answerable for Answered<B> {
    fn answerer(&self) -> Option<Answerer> {
        None
    }
}

impl Frontier for Asked {
    fn at(&self) -> ReadAt {
        ReadAt::Unsaid
    }
}

impl Frontier for LetGo {
    fn at(&self) -> ReadAt {
        ReadAt::Unsaid
    }
}
