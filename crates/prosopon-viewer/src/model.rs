use std::collections::{BTreeSet, VecDeque};

use prodrome::event::Hash;
use prodrome::fpl;
use prodrome::literal::Datetime;
use prodrome_json::FromJson;
use prosopon::answered;
use viewtree::Answer;

use crate::Effect;
use crate::address::{Address, Fragment, Github, Refused, Route, Stores, Whence};
use crate::ask::Ask;
use crate::bounds;
use crate::list::{Fetched, Listing, Missing, Object, Outcome};
use crate::msg::Msg;
use crate::names::Names;

/// What the host tells the page when it opens: the fragment of its address, and the instant its clock
/// reads, in ISO form. The library has no clock; every reading is at an instant the page gives.
#[derive(Debug, Clone, FromJson)]
pub struct Opening {
    pub hash: String,
    pub now: String,
}

/// The objects still to ask of the host, the ones asked and awaited, and what came.
#[derive(Debug, Clone)]
pub struct Fetching {
    now: Datetime,
    queue: VecDeque<Hash>,
    waiting: BTreeSet<Hash>,
    fetched: Fetched,
    bytes: usize,
}

/// Where the store's names are asked: its `index.json`, and where a `gh:` store has none, GitHub's listing.
#[derive(Debug, Clone)]
pub enum Source {
    Index,
    Tree(Box<Github>),
}

#[derive(Debug, Clone)]
pub enum Model {
    /// The fragment names no store this page can fetch, or the page moved to one it cannot show.
    Refused(Refused),
    /// The page shows `route` of `stores`, which load as `load` says.
    Open {
        stores: Box<Stores>,
        route: Route,
        load: Load,
    },
}

/// How far the store is read.
#[derive(Debug, Clone)]
pub enum Load {
    /// The store's names, asked.
    Naming {
        now: Datetime,
        from: Source,
    },
    Fetching(Box<Fetching>),
    /// The store is read, and the rows of its list are with the host to typeset.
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
        match (Fragment::read(&opening.hash), now) {
            (Err(refused), _) => (Model::Refused(refused), Vec::new()),
            (Ok(Fragment { stores, .. }), _) if stores.iter().count() > 1 => (
                Model::Refused(Refused::Several(stores.iter().count())),
                Vec::new(),
            ),
            (Ok(Fragment { route, stores }), Err(words)) => {
                let load = Load::Failed(words);
                let stores = Box::new(stores);
                (
                    Model::Open {
                        stores,
                        route,
                        load,
                    },
                    Vec::new(),
                )
            }
            (Ok(Fragment { route, stores }), Ok(now)) => {
                let asked = Effect::Get {
                    ask: Ask::Index,
                    path: stores.first().index_url(),
                };
                let from = Source::Index;
                let deadline = Effect::Timer {
                    ask: Ask::Deadline,
                    after: bounds::DEADLINE_MS,
                };
                let load = Load::Naming { now, from };
                let stores = Box::new(stores);
                (
                    Model::Open {
                        stores,
                        route,
                        load,
                    },
                    vec![asked, deadline],
                )
            }
        }
    }

    pub fn update(&mut self, msg: Msg) -> Vec<Effect> {
        match (&mut *self, msg) {
            (
                Model::Open { stores, route, .. },
                Msg::Moved(Ok(Fragment {
                    route: to,
                    stores: at,
                })),
            ) if **stores == at => {
                *route = to;
            }
            (Model::Open { .. }, Msg::Moved(Err(refused))) => *self = Model::Refused(refused),
            (Model::Open { stores, .. }, Msg::Moved(Ok(Fragment { stores: other, .. }))) => {
                *self = Model::Refused(Refused::Reopen {
                    shown: stores.to_string(),
                    asked: other.to_string(),
                });
            }
            (Model::Open { stores, load, .. }, Msg::Answered(ask, answer)) => {
                let (next, asked) = load.update(stores, ask, answer);
                if let Some(next) = next {
                    *load = next;
                }
                return asked;
            }
            (Model::Refused(_), Msg::Moved(_) | Msg::Answered(..)) => {}
        }
        Vec::new()
    }
}

impl Load {
    /// What the load becomes at the host's answer to `ask`, where it changes, and what is asked next.
    fn update(&mut self, stores: &Stores, ask: Ask, answer: Answer) -> (Option<Load>, Vec<Effect>) {
        let store = stores.first();
        let (next, asked) = match (&mut *self, ask) {
            (
                Load::Naming {
                    now,
                    from: Source::Index,
                },
                Ask::Index,
            ) => match (answer, &store.whence) {
                // A host with no `index.json` may still be listed, if it is GitHub.
                (Answer::Refused { status: 404, .. }, Whence::Github(github)) => {
                    let asked = Effect::Get {
                        ask: Ask::Tree,
                        path: github.tree_url(),
                    };
                    let from = Source::Tree(Box::new(github.clone()));
                    (Load::Naming { now: *now, from }, vec![asked])
                }
                (Answer::Refused { status: 404, .. }, Whence::Base(base)) => failed(format!(
                    "{base} has no index.json, and a plain host cannot list objects/: write one with `prodrome manifest`"
                )),
                (answer, _) => match answered::<Vec<String>>(answer).and_then(Names::of_index) {
                    Ok(names) => Fetching::begin(stores, *now, names),
                    Err(words) => failed(format!("index.json: {words}")),
                },
            },
            (
                Load::Naming {
                    now,
                    from: Source::Tree(github),
                },
                Ask::Tree,
            ) => match tree(answer).and_then(|listing| Names::of_tree(github, &listing)) {
                Ok(names) => Fetching::begin(stores, *now, names),
                Err(words) => failed(words),
            },
            (Load::Fetching(fetching), Ask::Object(name)) => {
                fetching.arrived(name, answer);
                let asked = fetching.ask_more(store);
                if fetching.waiting.is_empty() {
                    fetching.listed(stores)
                } else {
                    return (None, asked);
                }
            }
            (Load::Fetching(fetching), Ask::Deadline) => {
                fetching.give_up(&deadline_words());
                fetching.listed(stores)
            }
            (Load::Naming { .. }, Ask::Deadline) => {
                failed(format!("the store's names were {}", deadline_words()))
            }
            (Load::Typesetting(listing), Ask::Typeset) => match answer {
                Answer::Done { .. } => (Load::Listed(listing.clone()), Vec::new()),
                Answer::Refused { words, .. } => failed(words),
            },
            (
                Load::Naming { .. }
                | Load::Fetching(_)
                | Load::Typesetting(_)
                | Load::Listed(_)
                | Load::Failed(_),
                Ask::Index | Ask::Tree | Ask::Object(_) | Ask::Deadline | Ask::Typeset,
            ) => return (None, Vec::new()),
        };
        (Some(next), asked)
    }
}

impl Fetching {
    /// The store's names are here: the first objects are asked for.
    fn begin(stores: &Stores, now: Datetime, names: Names) -> (Load, Vec<Effect>) {
        let mut fetching = Fetching {
            now,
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
        let asked = fetching.ask_more(stores.first());
        if fetching.waiting.is_empty() {
            fetching.listed(stores)
        } else {
            (Load::Fetching(Box::new(fetching)), asked)
        }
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
    fn ask_more(&mut self, store: &Address) -> Vec<Effect> {
        let room = bounds::AT_ONCE.saturating_sub(self.waiting.len());
        let next: Vec<Hash> = self.queue.drain(..room.min(self.queue.len())).collect();
        next.into_iter()
            .map(|name| {
                self.waiting.insert(name);
                Effect::Get {
                    ask: Ask::Object(name),
                    path: store.object_url(&name),
                }
            })
            .collect()
    }

    /// Every object is here: the list is read, and its rows go to the host to typeset.
    fn listed(&self, stores: &Stores) -> (Load, Vec<Effect>) {
        let outcomes = [Outcome::Fetched(self.fetched.clone())];
        match Listing::read(&outcomes, stores, self.now) {
            Ok(listing) => {
                let asked = Effect::Post {
                    ask: Ask::Typeset,
                    path: Ask::LIST.to_owned(),
                    body: listing.rows.clone(),
                };
                (Load::Typesetting(listing), vec![asked])
            }
            Err(unread) => failed(unread.to_string()),
        }
    }
}

fn failed(words: String) -> (Load, Vec<Effect>) {
    (Load::Failed(words.clone()), vec![Effect::Toast { words }])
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
