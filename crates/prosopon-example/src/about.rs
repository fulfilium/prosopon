//! The About page: words, and two numbers the office answers. It writes nothing, so it has no store and no clock.

use crate::office;
use components::button::button;
use components::go::Go;
use components::shell::{Back, page as shell};
use viewtree::gap::TRY_AGAIN;
use viewtree::kit::para;
use viewtree::reads::{Again, Defines, Frame, Head, Page, Standing, head, page, read};
use viewtree::{Node, question, view};

question!(Added, office::ADDED_AT, u64);
question!(Held, office::HELD_AT, u64);

pub struct About;

impl Defines for About {
    type T = (u64, u64);
    fn page() -> Page<(u64, u64)> {
        page(
            head("About this office"),
            read(&Added).zip(read(&Held)),
            |&(added, held)| {
                view! { Div "about" [
                    para("added", format!("{added} tasks were ever added.")),
                    para("held", format!("The office holds {held} things in all.")),
                ] }
            },
        )
    }
}

/// What a person is told while the office cannot be reached and the page shows what it last said.
fn last_said(since: i64) -> String {
    chrono::DateTime::from_timestamp_millis(since).map_or_else(
        || "The office cannot be reached. This is what it last said.".to_owned(),
        |at| {
            format!(
                "The office cannot be reached. This is what it said at {} UTC.",
                at.format("%H:%M")
            )
        },
    )
}

/// The office's chrome: every standing of the page sits in the shell, under the page's title.
pub struct Chrome;

impl Frame for Chrome {
    fn draw(head: Head<Again>, standing: Standing<Node<Again>>) -> Node<Again> {
        let under = match standing {
            Standing::Shown(body) => body,
            Standing::Behind { body, since } => {
                view! { Div "behind" [para("since", last_said(since)), body] }
            }
            Standing::Loading => para("loading", "Loading…"),
            Standing::Refused { words } => view! { Div "refused" [
                para("words", words),
                button(TRY_AGAIN, Go::Act(Again)),
            ] },
        };
        shell(
            head.title,
            Back::Nowhere,
            view! { Div "body" [head.text, under] },
        )
    }
}
