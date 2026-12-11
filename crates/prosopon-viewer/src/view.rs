use viewtree::kit::para;
use viewtree::node::block;
use viewtree::{Attr, Node, view};

use crate::address::{Fragment, Key, Route, Stores};
use crate::list::{Listing, Order, Page, Standing};
use crate::model::{Load, Model};
use crate::msg::Msg;
use crate::names::Cut;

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
    /// What the page says above the list: why no todo has a price, that the names are not all of them, and each
    /// object left out.
    fn notices(&self) -> Vec<Node<Msg>> {
        let unpriced = match &self.order {
            Order::Priced => None,
            Order::Unpriced(why) => Some(para("notice", why.notice())),
        };
        let cut = match self.cut {
            Cut::Whole => None,
            Cut::Short => Some(para(
                "notice",
                "GitHub cut its listing short, so some objects may be missing: add an index.json to the store",
            )),
        };
        let left_out = self
            .left_out
            .iter()
            .map(|out| para("left-out", out.notice()));
        unpriced.into_iter().chain(cut).chain(left_out).collect()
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
    match listing.pages.get(&key.id) {
        None => view! { Section "todo" [
            to_list(stores),
            para("not-held", format!("The store holds no todo {}.", key.id.as_str())),
        ] },
        Some(page) => view! { Section "todo" [
            to_list(stores),
            view! { H1 "text" [page.todo.text.as_str()] },
            para("price", price(&listing.order, page)),
            groups(page),
            history(page),
        ] },
    }
}

fn price(order: &Order, page: &Page) -> String {
    match (&page.standing, order) {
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
