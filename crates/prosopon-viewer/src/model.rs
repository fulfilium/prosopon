use std::collections::BTreeSet;

use prodrome::event::Hash;
use prodrome::fpl;
use prodrome::literal::Datetime;
use prodrome_json::FromJson;
use prosopon::answered;
use viewtree::Answer;

use crate::Effect;
use crate::address::{Address, Github, Refused, Whence};
use crate::ask::Ask;
use crate::list::{Listing, Object};
use crate::msg::Msg;
use crate::names::Names;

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

/// Where the store's names are asked: its `index.json`, and where a `gh:` store has none, GitHub's listing.
#[derive(Debug, Clone)]
pub enum Source {
    Index,
    Tree(Box<Github>),
}

#[derive(Debug, Clone)]
pub enum Model {
    /// The fragment names no store this page can fetch.
    Refused(Refused),
    /// The store's names, asked.
    Naming {
        address: Address,
        now: Datetime,
        from: Source,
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
                    ask: Ask::Index,
                    path: address.index_url(),
                };
                let from = Source::Index;
                (Model::Naming { address, now, from }, vec![asked])
            }
        }
    }

    pub fn update(&mut self, msg: Msg) -> Vec<Effect> {
        let Msg::Answered(ask, answer) = msg;
        let (next, asked) = match (&mut *self, ask) {
            (
                Model::Naming {
                    address,
                    now,
                    from: Source::Index,
                },
                Ask::Index,
            ) => match (answer, &address.whence) {
                // A host with no `index.json` may still be listed, if it is GitHub.
                (Answer::Refused { status: 404, .. }, Whence::Github(github)) => {
                    let asked = Effect::Get {
                        ask: Ask::Tree,
                        path: github.tree_url(),
                    };
                    let from = Source::Tree(Box::new(github.clone()));
                    let (address, now) = (address.clone(), *now);
                    (Model::Naming { address, now, from }, vec![asked])
                }
                (Answer::Refused { status: 404, .. }, Whence::Base(base)) => failed(format!(
                    "{base} has no index.json, and a plain host cannot list objects/: write one with `prodrome manifest`"
                )),
                (answer, _) => match answered::<Vec<String>>(answer).and_then(Names::of_index) {
                    Ok(names) => Fetching::begin(address, *now, &names),
                    Err(words) => failed(format!("index.json: {words}")),
                },
            },
            (
                Model::Naming {
                    address,
                    now,
                    from: Source::Tree(github),
                },
                Ask::Tree,
            ) => match tree(answer).and_then(|listing| Names::of_tree(github, &listing)) {
                Ok(names) => Fetching::begin(address, *now, &names),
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
                Ask::Index | Ask::Tree | Ask::Object(_) | Ask::Typeset,
            ) => return Vec::new(),
        };
        *self = next;
        asked
    }
}

impl Fetching {
    /// The store's names are here: every object is asked for.
    fn begin(address: &Address, now: Datetime, names: &Names) -> (Model, Vec<Effect>) {
        let asked: Vec<Effect> = names
            .hashes
            .iter()
            .map(|name| Effect::Get {
                ask: Ask::Object(*name),
                path: address.object_url(name),
            })
            .collect();
        let fetching = Fetching {
            now,
            waiting: names.hashes.iter().copied().collect(),
            held: Vec::new(),
        };
        if fetching.waiting.is_empty() {
            fetching.listed()
        } else {
            (Model::Fetching(fetching), asked)
        }
    }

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

/// GitHub's listing, which is JSON.
fn tree(answer: Answer) -> Result<Vec<u8>, String> {
    match answer {
        Answer::Done { body } => Ok(body.bytes().to_vec()),
        Answer::Refused {
            status: 403 | 429, ..
        } => Err("GitHub allows a visitor who is not signed in a small number of listings an hour, and this browser may have used them: a store with an index.json needs no listing".to_owned()),
        Answer::Refused { words, .. } => Err(format!("the GitHub listing: {words}")),
    }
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
