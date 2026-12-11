//! The list of a store's open todos, read from the objects the host fetched. The order and the prices are
//! the library's (`view::list_order_by` over `Plan::price`, or `view::list_order` where the store has no one
//! root); this module sorts and prices nothing.

use std::collections::BTreeMap;

use prodrome::composed::Composed;
use prodrome::event::{Hash, TodoEvent, TodoId};
use prodrome::fold;
use prodrome::fpl::{self, Env, Stores};
use prodrome::groups::{Plan, Root};
use prodrome::literal::Datetime;
use prodrome::policy::Untrusted;
use prodrome::reference::Todo;
use prodrome::registers;
use prodrome::view::{self, Entry};
use prodrome_wasm_exports::{Replica, Sender, SideReplica};
use serde::Serialize;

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

/// A todo named by what it says.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Named {
    pub id: String,
    pub text: String,
}

/// An open todo: the price against the root, which a store with no one root does not give, and the groups
/// that name it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Row {
    #[serde(flatten)]
    pub todo: Named,
    pub price: Option<f64>,
    pub groups: Vec<Named>,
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
    pub rows: Vec<Row>,
}

/// What the page says is wrong: the library's words.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct Unread(String);

impl Listing {
    /// The open todos of `objects`, at `now`.
    pub fn read(objects: &[Object], now: Datetime) -> Result<Self, Unread> {
        let replica = Replica::<Composed<Todo>>::composed(
            &serde_json::to_string(objects).map_err(|e| Unread(e.to_string()))?,
            Sender::Stranger,
        )
        .map(SideReplica::of)
        .map_err(Unread)?;
        let (_, (nodes, library)) = replica.read().map_err(Unread)?;
        let view::Read { set, mut entries } =
            view::read_with(nodes, library, now, &Untrusted::none(), &Stores::new())
                .map_err(|e| Unread(e.to_string()))?;
        entries.retain(Entry::is_open);

        let none = Env::new();
        let env = entries
            .first()
            .and_then(|entry| set.member(&fold::prodrome_of(entry.genesis.as_ref())))
            .map_or(&none, |member| &member.env);
        let plan = Plan::read(&entries, env, fpl::instant_of(now)).map_err(|e| Unread(e.0))?;

        let texts = texts(nodes, now);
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
        let rows = entries
            .iter()
            .map(|entry| Row {
                todo: said(&entry.key),
                price: plan.price(&entry.key),
                groups: plan.groups_of(&entry.key).map(said).collect(),
            })
            .collect();
        Ok(Listing { order, rows })
    }
}

/// What each todo says: the body of its content record where it has one, and the text of its `Created`
/// otherwise.
fn texts(nodes: &[registers::Node<TodoEvent<Todo>>], now: Datetime) -> BTreeMap<TodoId, String> {
    let mut texts = BTreeMap::new();
    for event in nodes.iter().filter_map(registers::Node::event) {
        if let TodoEvent::Created(created) = event {
            texts.insert(created.todo.clone(), created.text.clone());
        }
    }
    for prodrome in registers::fold(nodes).prodromes().values() {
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
