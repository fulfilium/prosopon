//! How far each store of the link is read: its names asked, its objects fetched at most `bounds::AT_ONCE` at a
//! time, and what came. A store is read on its own, so one that fails leaves the others to list.

use std::collections::{BTreeSet, VecDeque};

use prodrome::event::Hash;
use prosopon::answered;
use viewtree::Answer;

use crate::Effect;
use crate::address::{Address, Github, Stores, Whence};
use crate::ask::Ask;
use crate::bounds;
use crate::list::{Fetched, Missing, Object, Outcome};
use crate::names::Names;

/// Where a store's names are asked: its `index.json`, and where a `gh:` store has none, GitHub's listing.
#[derive(Debug, Clone)]
pub enum Source {
    Index,
    Tree(Box<Github>),
}

/// The objects of one store still to ask of the host, the ones asked and awaited, and what came.
#[derive(Debug, Clone)]
pub struct Fetching {
    queue: VecDeque<Hash>,
    waiting: BTreeSet<Hash>,
    fetched: Fetched,
    bytes: usize,
}

/// How far one store is read.
#[derive(Debug, Clone)]
pub enum Progress {
    /// The store's names, asked.
    Naming(Source),
    Fetching(Box<Fetching>),
    /// The store is read as far as the host gave it, or not at all.
    Done(Outcome),
}

/// Every store of the link, in its order, with how far each is read.
#[derive(Debug, Clone)]
pub struct Reading {
    stores: Vec<(Address, Progress)>,
}

impl Reading {
    /// Every store's names are asked.
    #[must_use]
    pub fn begin(stores: &Stores) -> (Self, Vec<Effect>) {
        let asked = stores
            .iter()
            .enumerate()
            .map(|(at, store)| Effect::Get {
                ask: Ask::Index(at),
                path: store.index_url(),
            })
            .collect();
        let reading = Reading {
            stores: stores
                .iter()
                .map(|store| (store.clone(), Progress::Naming(Source::Index)))
                .collect(),
        };
        (reading, asked)
    }

    /// The host's answer to `ask`, and what is asked next. An ask of this program names a store of the link by
    /// its place in the link.
    pub fn answered(&mut self, ask: Ask, answer: Answer) -> Vec<Effect> {
        match ask {
            Ask::Index(at) | Ask::Tree(at) | Ask::Object(at, _) => {
                let (store, progress) = &mut self.stores[at];
                progress.update(at, store, ask, answer)
            }
            Ask::Deadline => {
                self.stores
                    .iter_mut()
                    .for_each(|(_, progress)| progress.give_up());
                Vec::new()
            }
            Ask::Typeset => Vec::new(),
        }
    }

    /// What each store gave, once every store is done.
    #[must_use]
    pub fn outcomes(&self) -> Option<Vec<&Outcome>> {
        self.stores
            .iter()
            .map(|(_, progress)| match progress {
                Progress::Done(outcome) => Some(outcome),
                Progress::Naming(_) | Progress::Fetching(_) => None,
            })
            .collect()
    }
}

impl Progress {
    fn update(&mut self, at: usize, store: &Address, ask: Ask, answer: Answer) -> Vec<Effect> {
        let (next, asked) = match (&mut *self, ask) {
            (Progress::Naming(Source::Index), Ask::Index(_)) => match (answer, &store.whence) {
                // A host with no `index.json` may still be listed, if it is GitHub.
                (Answer::Refused { status: 404, .. }, Whence::Github(github)) => {
                    let asked = Effect::Get {
                        ask: Ask::Tree(at),
                        path: github.tree_url(),
                    };
                    let from = Source::Tree(Box::new(github.clone()));
                    (Progress::Naming(from), vec![asked])
                }
                (Answer::Refused { status: 404, .. }, Whence::Base(base)) => failed(format!(
                    "{base} has no index.json, and a plain host cannot list objects/: write one with `prodrome manifest`"
                )),
                (answer, _) => match answered::<Vec<String>>(answer).and_then(Names::of_index) {
                    Ok(names) => Fetching::begin(at, store, names),
                    Err(words) => failed(format!("index.json: {words}")),
                },
            },
            (Progress::Naming(Source::Tree(github)), Ask::Tree(_)) => {
                match tree(answer).and_then(|listing| Names::of_tree(github, &listing)) {
                    Ok(names) => Fetching::begin(at, store, names),
                    Err(words) => failed(words),
                }
            }
            (Progress::Fetching(fetching), Ask::Object(_, name)) => {
                fetching.arrived(name, answer);
                let asked = fetching.ask_more(at, store);
                if fetching.waiting.is_empty() {
                    (Progress::Done(Outcome::Fetched(fetching.take())), asked)
                } else {
                    return asked;
                }
            }
            (
                Progress::Naming(_) | Progress::Fetching(_) | Progress::Done(_),
                Ask::Index(_) | Ask::Tree(_) | Ask::Object(..) | Ask::Deadline | Ask::Typeset,
            ) => return Vec::new(),
        };
        *self = next;
        asked
    }

    /// The page stops waiting: what has not come is left out, with the page's bound as the words.
    fn give_up(&mut self) {
        let outcome = match self {
            Progress::Naming(_) => {
                Outcome::Failed(format!("the store's names were {}", deadline_words()))
            }
            Progress::Fetching(fetching) => {
                fetching.give_up(&deadline_words());
                Outcome::Fetched(fetching.take())
            }
            Progress::Done(_) => return,
        };
        *self = Progress::Done(outcome);
    }
}

fn failed(words: String) -> (Progress, Vec<Effect>) {
    (Progress::Done(Outcome::Failed(words)), Vec::new())
}

impl Fetching {
    /// The store's names are here: the first objects are asked for.
    fn begin(at: usize, store: &Address, names: Names) -> (Progress, Vec<Effect>) {
        let mut fetching = Fetching {
            queue: names
                .hashes
                .into_iter()
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect(),
            waiting: BTreeSet::new(),
            fetched: Fetched {
                cut: names.cut,
                held: Vec::new(),
                missing: Vec::new(),
            },
            bytes: 0,
        };
        let asked = fetching.ask_more(at, store);
        if fetching.waiting.is_empty() {
            (Progress::Done(Outcome::Fetched(fetching.take())), asked)
        } else {
            (Progress::Fetching(Box::new(fetching)), asked)
        }
    }

    /// What came, leaving nothing to ask: the store is done.
    fn take(&mut self) -> Fetched {
        std::mem::take(&mut self.fetched)
    }

    /// The host's answer to the ask for `name`: the object is held, or left out with the host's words.
    fn arrived(&mut self, name: Hash, answer: Answer) {
        self.waiting.remove(&name);
        match text(answer) {
            Ok(text) => {
                self.bytes += text.len();
                self.fetched.held.push(Object::new(&name, text));
                if self.bytes > bounds::STORE_BYTES {
                    let words = format!(
                        "the store holds more than {} bytes of objects, the page's bound",
                        bounds::STORE_BYTES
                    );
                    self.leave_queue(&words);
                }
            }
            Err(words) => self.leave_out(vec![name], &words),
        }
    }

    /// Stops asking, and leaves out every object not yet held, those asked and those not.
    fn give_up(&mut self, words: &str) {
        let asked: Vec<Hash> = std::mem::take(&mut self.waiting).into_iter().collect();
        self.leave_out(asked, words);
        self.leave_queue(words);
    }

    fn leave_queue(&mut self, words: &str) {
        let rest: Vec<Hash> = self.queue.drain(..).collect();
        self.leave_out(rest, words);
    }

    fn leave_out(&mut self, names: Vec<Hash>, words: &str) {
        let words = words.to_owned();
        self.fetched
            .missing
            .extend(names.into_iter().map(|name| Missing {
                name,
                words: words.clone(),
            }));
    }

    /// Asks for as many of the objects still to ask as the bound on requests at once leaves room for.
    fn ask_more(&mut self, at: usize, store: &Address) -> Vec<Effect> {
        let room = bounds::AT_ONCE.saturating_sub(self.waiting.len());
        let next: Vec<Hash> = self.queue.drain(..room.min(self.queue.len())).collect();
        next.into_iter()
            .map(|name| {
                self.waiting.insert(name);
                Effect::Get {
                    ask: Ask::Object(at, name),
                    path: store.object_url(&name),
                }
            })
            .collect()
    }
}

fn deadline_words() -> String {
    format!(
        "not read within {} s, the page's bound",
        bounds::DEADLINE_MS / 1000
    )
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
