use viewtree::kit::para;
use viewtree::node::block;
use viewtree::{Node, view};

use crate::list::{Listing, Order};
use crate::model::Model;
use crate::msg::Msg;
use crate::names::Cut;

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
            Model::Listed(listing) => view! { Div "viewer" [listing.notices(), list()] },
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
