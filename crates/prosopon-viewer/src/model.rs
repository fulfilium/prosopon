use std::collections::BTreeSet;

use prodrome::event::Hash;
use prodrome::fpl;
use prodrome::literal::Datetime;
use prodrome_json::FromJson;
use prosopon::answered;
use viewtree::Answer;

use crate::Effect;
use crate::address::{Address, Refused};
use crate::ask::Ask;
use crate::list::{Listing, Object};
use crate::msg::Msg;

/// What the host tells the page when it opens: the fragment of its address, and the instant its clock
/// reads, in ISO form. The library has no clock; every reading is at an instant the page gives.
#[derive(Debug, Clone, FromJson)]
pub struct Opening {
    pub hash: String,
    pub now: String,
}

/// The objects asked of the host, the ones still awaited, and the ones that came.
#[derive(Debug, Clone)]
pub struct Fetching {
    now: Datetime,
    waiting: BTreeSet<Hash>,
    held: Vec<Object>,
}

#[derive(Debug, Clone)]
pub enum Model {
    /// The fragment names no store this page can fetch.
    Refused(Refused),
    /// The store's names, asked.
    Naming {
        address: Address,
        now: Datetime,
    },
    Fetching(Fetching),
    /// The list is read, and its rows are with the host to typeset.
    Typesetting(Listing),
    /// The host typeset the list, and the block of its page shows it.
    Listed(Listing),
    /// What went wrong, in words.
    Failed(String),
}

impl Model {
    /// Asks for the store's names, where the fragment names a store.
    #[must_use]
    pub fn start(opening: &Opening) -> (Self, Vec<Effect>) {
        let now = fpl::parse_iso(&opening.now)
            .map_err(|e| e.to_string())
            .and_then(|instant| fpl::datetime_of(instant).map_err(|e| e.to_string()))
            .map_err(|e| format!("the page's clock: {e}"));
        match (Address::of_fragment(&opening.hash), now) {
            (Err(refused), _) => (Model::Refused(refused), Vec::new()),
            (Ok(_), Err(words)) => (Model::Failed(words), Vec::new()),
            (Ok(address), Ok(now)) => {
                let asked = Effect::Get {
                    ask: Ask::Names,
                    path: address.index_url(),
                };
                (Model::Naming { address, now }, vec![asked])
            }
        }
    }

    pub fn update(&mut self, msg: Msg) -> Vec<Effect> {
        let Msg::Answered(ask, answer) = msg;
        let (next, asked) = match (&mut *self, ask) {
            (Model::Naming { address, now }, Ask::Names) => match names(answer) {
                Ok(names) => {
                    let asked: Vec<Effect> = names
                        .iter()
                        .map(|name| Effect::Get {
                            ask: Ask::Object(*name),
                            path: address.object_url(name),
                        })
                        .collect();
                    let fetching = Fetching {
                        now: *now,
                        waiting: names.into_iter().collect(),
                        held: Vec::new(),
                    };
                    if fetching.waiting.is_empty() {
                        fetching.listed()
                    } else {
                        (Model::Fetching(fetching), asked)
                    }
                }
                Err(words) => failed(words),
            },
            (Model::Fetching(fetching), Ask::Object(name)) => match text(answer) {
                Ok(text) => {
                    fetching.waiting.remove(&name);
                    fetching.held.push(Object::new(&name, text));
                    if !fetching.waiting.is_empty() {
                        return Vec::new();
                    }
                    fetching.listed()
                }
                Err(words) => failed(format!("object {}: {words}", name.to_hex())),
            },
            (Model::Typesetting(listing), Ask::Typeset) => match answer {
                Answer::Done { .. } => (Model::Listed(listing.clone()), Vec::new()),
                Answer::Refused { words, .. } => failed(words),
            },
            (
                Model::Refused(_)
                | Model::Naming { .. }
                | Model::Fetching(_)
                | Model::Typesetting(_)
                | Model::Listed(_)
                | Model::Failed(_),
                Ask::Names | Ask::Object(_) | Ask::Typeset,
            ) => return Vec::new(),
        };
        *self = next;
        asked
    }
}

impl Fetching {
    /// Every object is here: the list is read, and its rows go to the host to typeset.
    fn listed(&self) -> (Model, Vec<Effect>) {
        match Listing::read(&self.held, self.now) {
            Ok(listing) => {
                let asked = Effect::Post {
                    ask: Ask::Typeset,
                    path: Ask::LIST.to_owned(),
                    body: listing.rows.clone(),
                };
                (Model::Typesetting(listing), vec![asked])
            }
            Err(unread) => failed(unread.to_string()),
        }
    }
}

fn failed(words: String) -> (Model, Vec<Effect>) {
    (Model::Failed(words.clone()), vec![Effect::Toast { words }])
}

/// The names of `index.json`.
fn names(answer: Answer) -> Result<Vec<Hash>, String> {
    answered::<Vec<String>>(answer)?
        .into_iter()
        .map(|name| {
            Hash::new(name.clone()).map_err(|_| format!("{name:?} is not an object's name"))
        })
        .collect()
}

/// An object's print, which is not JSON.
fn text(answer: Answer) -> Result<String, String> {
    match answer {
        Answer::Done { body } => {
            String::from_utf8(body.bytes().to_vec()).map_err(|_| "it is not UTF-8 text".to_owned())
        }
        Answer::Refused { words, .. } => Err(words),
    }
}
