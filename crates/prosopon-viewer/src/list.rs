//! The list of a store's open todos and the page of each todo, read from the objects the host fetched. The order
//! and the prices are the library's (`view::list_order_by` over `Plan::price`, or `view::list_order` where the
//! store has no one root), the groups are `Plan::groups_of`, and a todo's history is the stream of its entry
//! (`Entry::stream`, read as `registers::Folded::stream` stamps it); this module sorts and prices nothing.

use std::collections::{BTreeMap, BTreeSet};

use prodrome::composed::Composed;
use prodrome::dag::{Excluded, Unread as Unparsed};
use prodrome::event::{Hash, TodoEvent, TodoId};
use prodrome::fold;
use prodrome::fpl::{self, Env};
use prodrome::groups::{Plan, Root};
use prodrome::literal::Datetime;
use prodrome::policy::Untrusted;
use prodrome::reference::Todo;
use prodrome::registers;
use prodrome::view::{self, Entry};
use prodrome_wasm_exports::{Replica, Sender, SideReplica};
use serde::Serialize;

use crate::address::{Fragment, Key, Pin, Route, Stores};
use crate::names::Cut;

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
#[derive(Debug, Clone)]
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

/// A todo named by what it says.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Named {
    pub id: String,
    pub text: String,
}

/// An open todo: the price against the root, which a store with no one root does not give, the groups
/// that name it, and the address of its page.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Row {
    #[serde(flatten)]
    pub todo: Named,
    pub price: Option<f64>,
    pub groups: Vec<Named>,
    pub href: String,
}

/// Whether a todo is in the list.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Standing {
    /// Open, with the price against the root where the store has one.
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
    /// The object that carries the event.
    pub object: Hash,
}

/// A todo's page: what it says, where it stands, the groups that name it, and the events of its entry in the
/// library's causal order.
#[derive(Debug, Clone, PartialEq)]
pub struct Page {
    pub todo: Named,
    pub standing: Standing,
    pub groups: Vec<Named>,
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

/// How the rows were ordered.
#[derive(Debug, Clone, PartialEq)]
pub enum Order {
    /// By price, lowest first.
    Priced,
    Unpriced(Unpriced),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Listing {
    pub order: Order,
    /// The open todos, in the order the page lists them.
    pub rows: Vec<Row>,
    /// Every todo the store holds, open or not.
    pub pages: BTreeMap<TodoId, Page>,
    /// What the list does not hold, in the order of the names.
    pub left_out: Vec<LeftOut>,
    pub cut: Cut,
}

/// Why the page shows no list.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Unread {
    /// The library's words.
    #[error("{0}")]
    Library(String),
    /// The link pins a genesis that the store does not hold (the check of `join::group`, for the one address).
    #[error("the link expects the genesis {}, and this store holds {}", short(.wanted), found(.held))]
    Unpinned { wanted: Hash, held: BTreeSet<Hash> },
}

/// A genesis by its first 12 characters.
fn short(name: &Hash) -> String {
    name.to_hex()[..12].to_owned()
}

fn found(geneses: &BTreeSet<Hash>) -> String {
    if geneses.is_empty() {
        "none".to_owned()
    } else {
        geneses.iter().map(short).collect::<Vec<_>>().join(", ")
    }
}

impl Listing {
    /// The open todos of what the host served, at `now`. An object that does not hash to its name, or is not an
    /// object, is left out with everything that rests on it, as the library's `Replica` reads it.
    pub fn read(fetched: &Fetched, stores: &Stores, now: Datetime) -> Result<Self, Unread> {
        let replica = Replica::<Composed<Todo>>::composed(
            &serde_json::to_string(&fetched.held).map_err(|e| Unread::Library(e.to_string()))?,
            Sender::Stranger,
        )
        .map(SideReplica::of)
        .map_err(Unread::Library)?;
        let (read, (nodes, library)) = replica.read().map_err(Unread::Library)?;
        if let Pin::Genesis(wanted) = &stores.first().pin {
            let held = read.dag.geneses();
            if !held.contains(wanted) {
                return Err(Unread::Unpinned {
                    wanted: *wanted,
                    held,
                });
            }
        }
        let left_out = left_out(read.excluded, &fetched.missing);
        let view::Read { set, entries } =
            view::read_with(nodes, library, now, &Untrusted::none(), &fpl::Stores::new())
                .map_err(|e| Unread::Library(e.to_string()))?;
        let (mut entries, closed): (Vec<_>, Vec<_>) = entries.into_iter().partition(Entry::is_open);

        let none = Env::new();
        let env = entries
            .first()
            .and_then(|entry| set.member(&fold::prodrome_of(entry.genesis.as_ref())))
            .map_or(&none, |member| &member.env);
        let plan =
            Plan::read(&entries, env, fpl::instant_of(now)).map_err(|e| Unread::Library(e.0))?;

        let folded = registers::fold(nodes);
        let texts = texts(nodes, &folded, now);
        let said = |id: &TodoId| Named {
            id: id.as_str().to_owned(),
            text: texts.get(id).cloned().unwrap_or_default(),
        };
        let order = match plan.root() {
            Root::One(_) => Order::Priced,
            Root::Missing => Order::Unpriced(Unpriced::NoRoot),
            Root::Several(roots) => Order::Unpriced(Unpriced::Several(
                roots.iter().map(|id| id.as_str().to_owned()).collect(),
            )),
        };
        match order {
            Order::Priced => entries
                .sort_by(|a, b| view::list_order_by(|entry| plan.price(&entry.key), |_| (), a, b)),
            Order::Unpriced(_) => entries.sort_by(view::list_order),
        }
        let groups = |entry: &Entry<TodoEvent<Todo>>| -> Vec<Named> {
            plan.groups_of(&entry.key).map(said).collect()
        };
        let page = |entry: &Entry<TodoEvent<Todo>>, standing| Page {
            todo: said(&entry.key),
            standing,
            groups: groups(entry),
            history: folded
                .stream(&entry.genesis, &entry.key)
                .iter()
                .map(|stamp| Event {
                    at: fpl::iso(fpl::instant_of(stamp.event.at())),
                    kind: stamp.event.kind_name(),
                    actor: stamp.event.actor().as_str().to_owned(),
                    object: stamp.name,
                })
                .collect(),
        };
        let rows = entries
            .iter()
            .map(|entry| Row {
                todo: said(&entry.key),
                price: plan.price(&entry.key),
                groups: groups(entry),
                href: Fragment {
                    route: Route::Todo(Key {
                        part: None,
                        id: entry.key.clone(),
                    }),
                    stores: stores.clone(),
                }
                .to_string(),
            })
            .collect();
        let pages = entries
            .iter()
            .map(|entry| (entry, Standing::Open(plan.price(&entry.key))))
            .chain(closed.iter().map(|entry| (entry, Standing::Closed)))
            .map(|(entry, standing)| (entry.key.clone(), page(entry, standing)))
            .collect();
        Ok(Listing {
            order,
            rows,
            pages,
            left_out,
            cut: fetched.cut,
        })
    }
}

/// The objects `excluded` names, and the names the host did not serve, which the library knows only where
/// something rests on them.
fn left_out(excluded: &[Excluded], missing: &[Missing]) -> Vec<LeftOut> {
    let mut all: BTreeMap<Hash, LeftOut> = excluded
        .iter()
        .map(|out| {
            let why = out
                .why
                .as_ref()
                .map_or(Why::Unlisted, |why| Why::Unread(unread(&out.name, why)));
            let resting = out.resting.len();
            let name = out.name;
            (name, LeftOut { name, why, resting })
        })
        .collect();
    for Missing { name, words } in missing {
        let resting = all.get(name).map_or(0, |out| out.resting);
        let why = Why::Unserved(words.clone());
        all.insert(
            *name,
            LeftOut {
                name: *name,
                why,
                resting,
            },
        );
    }
    all.into_values().collect()
}

/// The library's words for a print that is not an object (`prodrome-wasm-exports`, in the notice of `join::list`).
fn unread(name: &Hash, why: &Unparsed) -> String {
    match why {
        Unparsed::Tampered(computed) => format!(
            "does not hash to its own name (tampered/corrupt): its bytes hash to {}",
            computed.to_hex()
        ),
        Unparsed::Io(_) | Unparsed::NotText | Unparsed::Unparsed(_) => {
            format!("failed to parse: {}", why.refusal(name))
        }
    }
}

/// What each todo says: the body of its content record where it has one, and the text of its `Created`
/// otherwise.
fn texts(
    nodes: &[registers::Node<TodoEvent<Todo>>],
    folded: &registers::Folded<TodoEvent<Todo>>,
    now: Datetime,
) -> BTreeMap<TodoId, String> {
    let mut texts = BTreeMap::new();
    for event in nodes.iter().filter_map(registers::Node::event) {
        if let TodoEvent::Created(created) = event {
            texts.insert(created.todo.clone(), created.text.clone());
        }
    }
    for prodrome in folded.prodromes().values() {
        for (todo, records) in fold::content(prodrome, fpl::instant_of(now)) {
            let body: Vec<&str> = records.iter().map(|r| r.payload.body.as_str()).collect();
            let body = body.join(" | ");
            if !body.is_empty() {
                texts.insert(todo, body);
            }
        }
    }
    texts
}
