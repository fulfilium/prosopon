use viewtree::kit::para;
use viewtree::node::block;
use viewtree::{Node, view};

use crate::list::Order;
use crate::model::Model;
use crate::msg::Msg;

impl Model {
    #[must_use]
    pub fn view(&self) -> Node<Msg> {
        match self {
            Model::Refused(refused) => {
                view! { Div "viewer" [para("refused", refused.to_string())] }
            }
            Model::Naming { .. } | Model::Fetching(_) | Model::Typesetting(_) => {
                view! { Div "viewer" [para("reading", "Reading the store")] }
            }
            Model::Failed(words) => view! { Div "viewer" [para("failed", words.as_str())] },
            Model::Listed(listing) => match &listing.order {
                Order::Priced => view! { Div "viewer" [list()] },
                Order::Unpriced(why) => {
                    view! { Div "viewer" [para("notice", why.notice()), list()] }
                }
            },
        }
    }
}

/// The page of the list's document that the host typesets into the block.
fn list() -> Node<Msg> {
    view! { Section "list" [block("1", "Typesetting")] }
}
