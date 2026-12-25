use components::{Disclosure, Fold, Header, Title, column, item, unfolds};
use viewtree::gap::Mark;
use viewtree::node::{block, text};
use viewtree::{Attr, Node, view};

use crate::model::{Load, Model, Notes};
use crate::msg::Msg;
use prosopon_store::address::{Fragment, Key, Route, Scope};
use prosopon_store::list::{Event, Listing, Order, Page, Standing, Wait};
use prosopon_store::note::Run;

impl Model {
    #[must_use]
    pub fn view(&self) -> Node<Msg> {
        match self {
            Model::Refused(refused) => {
                view! { Div "viewer" [view! { P "refused" [refused.to_string()] }] }
            }
            Model::Open {
                scope,
                route,
                load,
                notes: opened,
                ..
            } => match (load, route) {
                (Load::Failed(words), _) => {
                    view! { Div "viewer" [view! { P "failed" [words.as_str()] }] }
                }
                (Load::Typesetting(listing) | Load::Listed(listing), Route::Todo(key)) => {
                    view! { Div "viewer" [notices(listing), todo(listing, scope, key, opened)] }
                }
                (Load::Listed(listing), Route::List) => {
                    view! { Div "viewer" [notices(listing), list()] }
                }
                (Load::Reading { .. } | Load::Typesetting(_), _) => {
                    view! { Div "viewer" [view! { P "reading" ["Reading the store"] }] }
                }
            },
        }
    }
}

/// What the page says above the list: what could not be read, why no todo has a price, that the names are not all of
/// them, and each object left out.
fn notices(listing: &Listing) -> Vec<Node<Msg>> {
    listing
        .notices
        .iter()
        .map(|notice| view! { P {Attr::Class => notice.class()} [notice.said(listing.several())] })
        .collect()
}

/// The page of the list's document that the host typesets into the block.
fn list() -> Node<Msg> {
    view! { Section "list" [block("1", "Typesetting")] }
}

/// A link to the store's list, the one place every page of a todo leads back to.
fn to_list(scope: &Scope) -> Node<Msg> {
    let href = Fragment {
        route: Route::List,
        scope: scope.clone(),
    }
    .to_string();
    view! { A "to-list" {Attr::Href => href} ["The open todos"] }
}

/// The page of the todo `key`, or the words that the store holds none.
fn todo(listing: &Listing, scope: &Scope, key: &Key, opened: &Notes) -> Node<Msg> {
    match listing.page(key) {
        None => view! { Section "todo" [
            to_list(scope),
            view! { P "not-held" [format!("The store holds no todo {}.", key.id.as_str())] },
        ] },
        Some(page) => view! { Section "todo" [
            to_list(scope),
            view! { H1 "text" [page.todo.text.as_str()] },
            view! { P "price" [price(page)] },
            groups(page),
            view! { Div "waits" [wait_list("Waits on", &page.waits)] },
            view! { Div "waited-by" [wait_list("Waited on by", &page.waited_by)] },
            history(page, opened),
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
        .map(|group| view! { Li "in-group" [group.text.as_str()] })
        .collect();
    if named.is_empty() {
        view! { P "groups" ["In no group"] }
    } else {
        view! { Div "groups" [view! { P "heading" ["In the groups"] }, view! { Ul [named] }] }
    }
}

fn history(page: &Page, opened: &Notes) -> Node<Msg> {
    let events = page
        .history
        .iter()
        .map(|event| (event.object.to_hex(), happened(event, opened)));
    // Not `rows`: a row is news, and this page reads its store once, so all it draws is its load.
    view! { Div "history" [view! { P "heading" ["History"] }, column(events)] }
}

/// What happened, and under it the writer's note.
fn happened(event: &Event, opened: &Notes) -> Node<Msg> {
    let what = Title::new(format!("{} by {}", event.kind, event.actor)).facts([event.at.as_str()]);
    view! { Div "event" [item(what).draw(Mark::Quiet), said(event, opened)] }
}

/// A note longer than this is cut.
const LONG_CHARS: usize = 320;
const LONG_LINES: usize = 3;

/// The note whole, or cut behind a fold when it is long. The fold's title is one button, so a long note's links stand in
/// its body. No note draws nothing.
fn said(event: &Event, opened: &Notes) -> Option<Node<Msg>> {
    if event.note.is_empty() {
        return None;
    }
    let words: String = event.note.iter().map(Run::text).collect();
    if words.chars().count() <= LONG_CHARS && words.lines().count() <= LONG_LINES {
        let runs: Vec<Node<Msg>> = event
            .note
            .iter()
            .map(|run| match run {
                Run::Words(words) => text(words.as_str()),
                Run::Link(to) => link(to),
            })
            .collect();
        return Some(view! { P "note" [runs] });
    }
    let links: Vec<Node<Msg>> = event
        .note
        .iter()
        .filter_map(|run| match run {
            Run::Words(_) => None,
            Run::Link(to) => Some(link(to)),
        })
        .collect();
    let fold = opened.of(&event.object, Fold::Shut);
    let body = format!("note-{}", event.object.to_hex());
    let title = Header::drawn(words.clone(), vec![view! { Span "words" [words] }]);
    let long = unfolds(Disclosure::new(title, fold, body)).draw(Msg::Flip(event.object), || links);
    Some(view! { Div "long-note" [long] })
}

fn link(to: &str) -> Node<Msg> {
    view! { A "link" {Attr::Href => to} [to] }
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
        vec![view! { P "heading" [heading] }, view! { Ul [items] }]
    }
}
