use components::{Fold, Folds};
use prodrome::event::Hash;
use prodrome::fpl;
use prodrome::literal::Datetime;
use prodrome_json::FromJson;
use viewtree::Answer;

use crate::msg::Msg;
use prosopon::ToastKind;
use prosopon_store::Ask;
use prosopon_store::Effect;
use prosopon_store::address::{Fragment, Refused, Route, Scope};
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

/// The long notes a person opened, each by its event's object.
pub type Notes = Folds<Hash, 64>;

#[derive(Debug, Clone)]
pub enum Model {
    /// The fragment names a store this page cannot fetch, or the page moved to stores it cannot show.
    Refused(Refused),
    /// The page shows `route` of `scope`, which loads as `load` says. A fragment is read against `base`, the directory
    /// the page is served from.
    Open {
        base: String,
        scope: Box<Scope>,
        route: Route,
        load: Load,
        notes: Box<Notes>,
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
        let base = opening.base.clone();
        match (Fragment::read(&base, &opening.hash), now) {
            (Err(refused), _) => (Model::Refused(refused), Vec::new()),
            (Ok(Fragment { route, scope }), Err(words)) => {
                let load = Load::Failed(words);
                let scope = Box::new(scope);
                let open = Model::Open {
                    base,
                    scope,
                    route,
                    load,
                    notes: Box::default(),
                };
                (open, Vec::new())
            }
            (Ok(Fragment { route, scope }), Ok(now)) => {
                let (reading, mut asked) = Reading::begin(&scope.stores);
                asked.push(Effect::Timer {
                    ask: Ask::Deadline,
                    after: bounds::DEADLINE_MS,
                });
                let load = Load::Reading { now, reading };
                let scope = Box::new(scope);
                let open = Model::Open {
                    base,
                    scope,
                    route,
                    load,
                    notes: Box::default(),
                };
                (open, asked)
            }
        }
    }

    pub fn update(&mut self, msg: Msg) -> Vec<Effect> {
        match (&mut *self, msg) {
            (
                Model::Open {
                    base, scope, route, ..
                },
                Msg::Moved(hash),
            ) => match Fragment::read(base, &hash) {
                Ok(at) if **scope == at.scope => *route = at.route,
                Ok(other) => {
                    *self = Model::Refused(Refused::Reopen {
                        shown: scope.to_string(),
                        asked: other.scope.to_string(),
                    });
                }
                Err(refused) => *self = Model::Refused(refused),
            },
            (Model::Open { scope, load, .. }, Msg::Answered(ask, answer)) => {
                let (next, asked) = load.update(scope, ask, answer);
                if let Some(next) = next {
                    *load = next;
                }
                return asked;
            }
            (Model::Open { notes, .. }, Msg::Flip(event)) => {
                let want = notes.of(&event, Fold::Shut).flip();
                // With 64 notes open, another stays shut.
                let _ = notes.set(event, want);
                // A shut fold reads as one never set, so only the open ones are held.
                let open = notes.set_ones().into_iter();
                notes.follow(open.filter_map(|(key, fold)| (fold == Fold::Open).then_some(key)));
            }
            (Model::Refused(_), Msg::Moved(_) | Msg::Answered(..) | Msg::Flip(_)) => {}
        }
        Vec::new()
    }
}

impl Load {
    /// What the load becomes at the host's answer to `ask`, where it changes, and what is asked next.
    fn update(&mut self, scope: &Scope, ask: Ask, answer: Answer) -> (Option<Load>, Vec<Effect>) {
        match (&mut *self, ask) {
            (
                Load::Reading { now, reading },
                ask @ (Ask::Index(_) | Ask::Tree(_) | Ask::Object(..) | Ask::Deadline),
            ) => {
                let asked = reading.answered(ask, answer);
                match reading.outcomes() {
                    Some(outcomes) => {
                        let (next, effects) = listed(&outcomes, scope, *now);
                        (Some(next), [asked, effects].concat())
                    }
                    None => (None, asked),
                }
            }
            (Load::Typesetting(listing), Ask::Typeset) => match answer.body() {
                Ok(_) => (Some(Load::Listed(listing.clone())), Vec::new()),
                Err(words) => {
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
fn listed(outcomes: &[&Outcome], scope: &Scope, now: Datetime) -> (Load, Vec<Effect>) {
    match Listing::read(outcomes, scope, now) {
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
