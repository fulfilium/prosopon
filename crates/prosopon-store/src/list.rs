//! What the page shows of the stores it read: the open todos in one list, the page of each todo, and the
//! notices above them. The values are the library's reading (`read.rs`); this module says what each one is.

use std::collections::BTreeSet;

use prodrome::event::Hash;
use serde::Serialize;

use crate::address::{Key, Name, Objective, Part};
use crate::names::Cut;
use crate::note::Run;

/// One object as the host fetched it: the name it was asked by and the print it answered.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Object {
    pub hash: String,
    pub text: String,
}

impl Object {
    #[must_use]
    pub fn new(name: &Hash, text: String) -> Self {
        Object {
            hash: name.to_hex(),
            text,
        }
    }
}

/// What the host gave of a store: the objects it served, the names it did not serve (with its words), and whether
/// the listing of the names was cut short.
#[derive(Debug, Clone, Default)]
pub struct Fetched {
    pub cut: Cut,
    pub held: Vec<Object>,
    pub missing: Vec<Missing>,
}

/// A name the listing gave and the host did not serve.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Missing {
    pub name: Hash,
    pub words: String,
}

/// Why an object is not in the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Why {
    /// The host did not serve it, or not within the page's bounds: its words.
    Unserved(String),
    /// What the library says of the print: it does not hash to its name, or it is not an object.
    Unread(String),
    /// Objects rest on it, and the listing does not name it.
    Unlisted,
}

/// An object the list leaves out, with the number of objects that rest on it, which it leaves out with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeftOut {
    pub name: Hash,
    pub why: Why,
    pub resting: usize,
}

impl LeftOut {
    /// What the page says above the list.
    #[must_use]
    pub fn notice(&self) -> String {
        let why = match &self.why {
            Why::Unserved(words) => format!("the host did not serve it ({words})"),
            Why::Unread(words) => words.clone(),
            Why::Unlisted => "no object of the store is it".to_owned(),
        };
        let resting = match self.resting {
            0 => String::new(),
            1 => ", and 1 object that rests on it is left out with it".to_owned(),
            n => format!(", and {n} objects that rest on it are left out with it"),
        };
        format!("object {} is left out: {why}{resting}", short(&self.name))
    }
}

/// A genesis by its first 12 characters.
#[must_use]
pub fn short(name: &Hash) -> String {
    name.to_hex()[..12].to_owned()
}

fn found(geneses: &BTreeSet<Hash>) -> String {
    if geneses.is_empty() {
        "none".to_owned()
    } else {
        geneses.iter().map(short).collect::<Vec<_>>().join(", ")
    }
}

/// A todo named by what it says.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Named {
    pub id: String,
    pub text: String,
}

/// What a todo waits on, or what waits on it, as the library's join reads it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Wait {
    /// A todo of the list, whose page the label links to.
    Loaded { label: String, href: String },
    /// A todo of a store that the list does not hold: the wait reads as no value.
    Elsewhere { label: String },
    /// A todo that a store of the list does not hold.
    Unheld { label: String },
}

impl Wait {
    /// What the page says of the wait, where it does not link it.
    #[must_use]
    pub fn said(&self) -> String {
        match self {
            Wait::Loaded { label, .. } => label.clone(),
            Wait::Elsewhere { label } => format!("{label}, in a store not loaded"),
            Wait::Unheld { label } => format!("{label}, which its store does not hold"),
        }
    }
}

/// An open todo: the price under the page's objective, or against its store's root where the page names none (a
/// store with no one root does not give one), a group's none, the groups that name it, what it waits on, and the address of its page.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Row {
    #[serde(flatten)]
    pub todo: Named,
    /// The label of the part of the list the row is read in.
    pub store: String,
    pub price: Option<f64>,
    pub groups: Vec<Named>,
    pub waits: Vec<Wait>,
    pub href: String,
}

/// Whether a todo is in the list.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Standing {
    /// Open, with its price where the page's pricing gives one.
    Open(Option<f64>),
    /// Completed or cancelled: the list has no row for it, and it has no price.
    Closed,
}

/// One event of a todo's entry, as the library stamps it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    /// The instant the writer stamped, in ISO form.
    pub at: String,
    pub kind: &'static str,
    pub actor: String,
    /// What the writer said of it, and nothing where they said nothing.
    pub note: Vec<Run>,
    /// The object that carries the event.
    pub object: Hash,
}

/// A todo's page: what it says, where it stands, the groups that name it, what it waits on and what waits on
/// it, and the events of its entry in the library's causal order.
#[derive(Debug, Clone, PartialEq)]
pub struct Page {
    pub todo: Named,
    pub part: Part,
    pub order: Order,
    pub standing: Standing,
    pub groups: Vec<Named>,
    pub waits: Vec<Wait>,
    pub waited_by: Vec<Wait>,
    pub history: Vec<Event>,
}

/// Why a store has no price: the groups that no group names are none, or several.
#[derive(Debug, Clone, PartialEq)]
pub enum Unpriced {
    NoRoot,
    Several(Vec<String>),
}

impl Unpriced {
    /// What the page says above the list.
    #[must_use]
    pub fn notice(&self) -> String {
        match self {
            Unpriced::NoRoot => "This store has no root group, so no todo has a price. The list is in the order of each todo's own value.".to_owned(),
            Unpriced::Several(roots) => format!(
                "The groups {} are each named by no group, so this store has no one root and no todo has a price. The list is in the order of each todo's own value.",
                roots.join(", ")
            ),
        }
    }
}

/// How the rows of a part were ordered.
#[derive(Debug, Clone, PartialEq)]
pub enum Order {
    /// By price, lowest first.
    Priced,
    Unpriced(Unpriced),
}

/// What the page says above the list.
#[derive(Debug, Clone, PartialEq)]
pub enum Notice {
    /// The host's names or objects of a store could not be read, or the library could not read them.
    Unread {
        store: Name,
        words: String,
    },
    /// The link pins a genesis that the store does not hold, so the store is not in the list.
    Unpinned {
        store: Name,
        wanted: Hash,
        held: BTreeSet<Hash>,
    },
    /// Addresses that hold one prodrome, which the list shows as one store.
    Joined {
        stores: Vec<Name>,
    },
    /// A legacy chain beside another one, which the list shows neither of.
    Hidden {
        part: Part,
    },
    Unpriced {
        part: Part,
        why: Unpriced,
    },
    /// The listing of a store's names was cut short.
    Cut {
        store: Name,
    },
    LeftOut {
        store: Name,
        out: LeftOut,
    },
    /// The objective is no group of the listed stores: its store is not listed, or holds no group of that id.
    NoObjective {
        objective: Objective,
    },
    /// Members of the objective's tree that no listed store holds, each named as the reference wrote it.
    Lacking {
        labels: Vec<String>,
    },
}

impl Notice {
    /// The class of the paragraph that says it.
    #[must_use]
    pub fn class(&self) -> &'static str {
        match self {
            Notice::LeftOut { .. } => "left-out",
            Notice::Unread { .. }
            | Notice::Unpinned { .. }
            | Notice::Joined { .. }
            | Notice::Hidden { .. }
            | Notice::Unpriced { .. }
            | Notice::Cut { .. }
            | Notice::NoObjective { .. }
            | Notice::Lacking { .. } => "notice",
        }
    }

    /// The words of the notice, which name the store they are about where the list holds several.
    #[must_use]
    pub fn said(&self, several: bool) -> String {
        let by = |store: &str| {
            if several {
                format!("{store}: ")
            } else {
                String::new()
            }
        };
        match self {
            Notice::Unread { store, words } => format!("{}{words}", by(store.as_str())),
            Notice::Unpinned {
                store,
                wanted,
                held,
            } => format!(
                "{}the link expects the genesis {}, and this store holds {}",
                by(store.as_str()),
                short(wanted),
                found(held)
            ),
            Notice::Joined { stores } => {
                let names: Vec<&str> = stores.iter().map(Name::as_str).collect();
                format!(
                    "these {} addresses hold the same prodrome, and the page shows them as one store: {}",
                    names.len(),
                    names.join(", ")
                )
            }
            Notice::Hidden { part } => format!(
                "{part} is a legacy chain with no genesis, and so is another store of the link; one list cannot tell the items of two legacy chains apart, so the page shows neither: open each store alone"
            ),
            Notice::Unpriced { part, why } => format!("{}{}", by(part.as_str()), why.notice()),
            Notice::Cut { store } => format!(
                "{}GitHub cut its listing short, so some objects may be missing: add an index.json to the store",
                by(store.as_str())
            ),
            Notice::LeftOut { store, out } => format!("{}{}", by(store.as_str()), out.notice()),
            Notice::NoObjective { objective } => format!(
                "the objective {}/{} is no group of the stores in the list, so no todo is reached by it and each reads the price 1",
                short(&objective.genesis),
                objective.id.as_str()
            ),
            Notice::Lacking { labels } => format!(
                "the objective names {}, which no store in the list holds; they read as no value",
                labels.join(", ")
            ),
        }
    }
}

/// The open todos of the stores a link names, the page of each todo they hold, and what the page says above.
#[derive(Debug, Clone, PartialEq)]
pub struct Listing {
    /// The label of each store the link names.
    pub stores: Vec<Name>,
    pub notices: Vec<Notice>,
    /// The open todos, in the order the page lists them.
    pub rows: Vec<Row>,
    /// Every todo the stores hold, open or not, in the order of the list.
    pub pages: Vec<(Key, Page)>,
}

impl Listing {
    #[must_use]
    pub fn several(&self) -> bool {
        self.stores.len() > 1
    }

    /// The page `wanted` names: the one of that part and id, or where it names no part, the first that holds the id.
    #[must_use]
    pub fn page(&self, wanted: &Key) -> Option<&Page> {
        self.pages
            .iter()
            .find(|(key, _)| key == wanted || wanted.part.is_none() && key.id == wanted.id)
            .map(|(_, page)| page)
    }
}

/// What a store's host gave: the objects it served and the names it did not, or why nothing was read of it.
#[derive(Debug, Clone)]
pub enum Outcome {
    Fetched(Fetched),
    Failed(String),
}

/// Why the page shows no list.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Unread {
    /// The library's words.
    #[error("{0}")]
    Library(String),
    /// No store of the link is in the list, and the notices say why of each.
    #[error("{0}")]
    Nothing(String),
}
