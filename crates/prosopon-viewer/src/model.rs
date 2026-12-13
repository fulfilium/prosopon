use prodrome::fpl;
use prodrome::literal::Datetime;
use prodrome_json::FromJson;
use viewtree::Answer;

use crate::msg::Msg;
use prosopon::ToastKind;
use prosopon_store::Ask;
use prosopon_store::Effect;
use prosopon_store::address::{Fragment, Refused, Route, Stores};
use prosopon_store::bounds;
use prosopon_store::fetch::Reading;
use prosopon_store::list::{Listing, Outcome};

/// What the host tells the page when it opens: the fragment of its address, the directory it is served from
/// (its address without fragment or query, ending in `/`), and the instant its clock reads, in ISO form. The library has no clock; every reading is at an instant the page gives.
#[derive(Debug, Clone, FromJson)]
pub struct Opening {
    pub base: String,
    pub hash: String,
    pub now: String,
}

#[derive(Debug, Clone)]
pub enum Model {
    /// The fragment names a store this page cannot fetch, or the page moved to stores it cannot show.
    Refused(Refused),
    /// The page shows `route` of `stores`, which load as `load` says.
    Open {
        stores: Box<Stores>,
        route: Route,
        load: Load,
    },
}

/// How far the stores are read.
#[derive(Debug, Clone)]
pub enum Load {
    /// Each store's names and objects, asked at the instant `now` reads.
    Reading { now: Datetime, reading: Reading },
    /// The stores are read, and the rows of the list are with the host to typeset.
    Typesetting(Listing),
    /// The host typeset the list, and the block of its page shows it.
    Listed(Listing),
    /// What went wrong, in words.
    Failed(String),
}

impl Model {
    /// Asks for each store's names.
    #[must_use]
    pub fn start(opening: &Opening) -> (Self, Vec<Effect>) {
        let now = fpl::parse_iso(&opening.now)
            .map_err(|e| e.to_string())
            .and_then(|instant| fpl::datetime_of(instant).map_err(|e| e.to_string()))
            .map_err(|e| format!("the page's clock: {e}"));
        match (Fragment::read(&opening.base, &opening.hash), now) {
            (Err(refused), _) => (Model::Refused(refused), Vec::new()),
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
                let (reading, mut asked) = Reading::begin(&stores);
                asked.push(Effect::Timer {
                    ask: Ask::Deadline,
                    after: bounds::DEADLINE_MS,
                });
                let load = Load::Reading { now, reading };
                let stores = Box::new(stores);
                (
                    Model::Open {
                        stores,
                        route,
                        load,
                    },
                    asked,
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
        match (&mut *self, ask) {
            (
                Load::Reading { now, reading },
                ask @ (Ask::Index(_) | Ask::Tree(_) | Ask::Object(..) | Ask::Deadline),
            ) => {
                let asked = reading.answered(ask, answer);
                match reading.outcomes() {
                    Some(outcomes) => {
                        let (next, effects) = listed(&outcomes, stores, *now);
                        (Some(next), [asked, effects].concat())
                    }
                    None => (None, asked),
                }
            }
            (Load::Typesetting(listing), Ask::Typeset) => match answer {
                Answer::Done { .. } => (Some(Load::Listed(listing.clone())), Vec::new()),
                Answer::Refused { words, .. } => {
                    let (next, effects) = failed(words);
                    (Some(next), effects)
                }
            },
            (Load::Reading { .. }, Ask::Typeset)
            | (
                Load::Typesetting(_) | Load::Listed(_) | Load::Failed(_),
                Ask::Index(_) | Ask::Tree(_) | Ask::Object(..) | Ask::Deadline | Ask::Typeset,
            ) => (None, Vec::new()),
        }
    }
}

/// Every store is done: the list is read, and its rows go to the host to typeset.
fn listed(outcomes: &[&Outcome], stores: &Stores, now: Datetime) -> (Load, Vec<Effect>) {
    match Listing::read(outcomes, stores, now) {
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

fn failed(words: String) -> (Load, Vec<Effect>) {
    (
        Load::Failed(words.clone()),
        vec![Effect::Toast {
            words,
            kind: ToastKind::Error,
        }],
    )
}
