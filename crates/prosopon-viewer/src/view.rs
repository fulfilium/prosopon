use viewtree::kit::para;
use viewtree::node::block;
use viewtree::{Attr, Node, view};

use crate::address::{Fragment, Key, Route, Stores};
use crate::list::{Listing, Order, Page, Standing, Wait};
use crate::model::{Load, Model};
use crate::msg::Msg;

impl Model {
    #[must_use]
    pub fn view(&self) -> Node<Msg> {
        match self {
            Model::Refused(refused) => {
                view! { Div "viewer" [para("refused", refused.to_string())] }
            }
            Model::Open {
                stores,
                route,
                load,
            } => match (load, route) {
                (Load::Failed(words), _) => {
                    view! { Div "viewer" [para("failed", words.as_str())] }
                }
                (Load::Typesetting(listing) | Load::Listed(listing), Route::Todo(key)) => {
                    view! { Div "viewer" [listing.notices(), todo(listing, stores, key)] }
                }
                (Load::Listed(listing), Route::List) => {
                    view! { Div "viewer" [listing.notices(), list()] }
                }
                (Load::Naming { .. } | Load::Fetching(_) | Load::Typesetting(_), _) => {
                    view! { Div "viewer" [para("reading", "Reading the store")] }
                }
            },
        }
    }
}

impl Listing {
    /// What the page says above the list: what could not be read, why no todo has a price, that the names are
    /// not all of them, and each object left out.
    fn notices(&self) -> Vec<Node<Msg>> {
        self.notices
            .iter()
            .map(|notice| para(notice.class(), notice.said(self.several())))
            .collect()
    }
}

/// The page of the list's document that the host typesets into the block.
fn list() -> Node<Msg> {
    view! { Section "list" [block("1", "Typesetting")] }
}

/// A link to the store's list, the one place every page of a todo leads back to.
fn to_list(stores: &Stores) -> Node<Msg> {
    let href = Fragment {
        route: Route::List,
        stores: stores.clone(),
    }
    .to_string();
    view! { A "to-list" {Attr::Href => href} ["The open todos"] }
}

/// The page of the todo `key`, or the words that the store holds none.
fn todo(listing: &Listing, stores: &Stores, key: &Key) -> Node<Msg> {
    match listing.page(key) {
        None => view! { Section "todo" [
            to_list(stores),
            para("not-held", format!("The store holds no todo {}.", key.id.as_str())),
        ] },
        Some(page) => view! { Section "todo" [
            to_list(stores),
            view! { H1 "text" [page.todo.text.as_str()] },
            para("price", price(page)),
            groups(page),
            view! { Div "waits" [wait_list("Waits on", &page.waits)] },
            view! { Div "waited-by" [wait_list("Waited on by", &page.waited_by)] },
            history(page),
        ] },
    }
}

fn price(page: &Page) -> String {
    match (&page.standing, &page.order) {
        (Standing::Open(Some(price)), _) => {
            format!("Price {price:.2}, where lower is more urgent")
        }
        (Standing::Open(None), Order::Unpriced(why)) => why.notice(),
        (Standing::Open(None), Order::Priced) => "No price".to_owned(),
        (Standing::Closed, _) => {
            "No longer open, so it is not in the list and has no price".to_owned()
        }
    }
}

fn groups(page: &Page) -> Node<Msg> {
    let named: Vec<Node<Msg>> = page
        .groups
        .iter()
        .map(|group| view! { Li "group" [group.text.as_str()] })
        .collect();
    if named.is_empty() {
        para("groups", "In no group")
    } else {
        view! { Div "groups" [para("heading", "In the groups"), view! { Ul [named] }] }
    }
}

fn history(page: &Page) -> Node<Msg> {
    let events: Vec<Node<Msg>> = page
        .history
        .iter()
        .map(|event| {
            view! { Li "event" [format!("{} {} by {}", event.at, event.kind, event.actor)] }
        })
        .collect();
    view! { Div "history" [para("heading", "History"), view! { Ol [events] }] }
}

/// The todos a todo waits on, or that wait on it, each linked where the list holds it, and nothing where there are none.
fn wait_list(heading: &str, waits: &[Wait]) -> Vec<Node<Msg>> {
    let items: Vec<Node<Msg>> = waits
        .iter()
        .map(|wait| match wait {
            Wait::Loaded { label, href } => {
                view! { Li "wait" [view! { A "loaded" {Attr::Href => href.as_str()} [label.as_str()] }] }
            }
            Wait::Elsewhere { .. } | Wait::Unheld { .. } => view! { Li "wait" [wait.said()] },
        })
        .collect();
    if items.is_empty() {
        Vec::new()
    } else {
        vec![para("heading", heading), view! { Ul [items] }]
    }
}
