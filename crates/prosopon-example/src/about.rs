//! The About page: words, and two numbers the office answers. It writes nothing, so it has no store and no clock.

use crate::office;
use chrono::FixedOffset;
use components::button::button;
use components::go::Go;
use components::shell::{Back, page as shell};
use prodrome_json::FromJson;
use viewtree::gap::TRY_AGAIN;
use viewtree::kit::Reading;
use viewtree::reads::{Again, Defines, Frame, Head, Page, Standing, head, page, read};
use viewtree::{Node, question, view};

question!(Added, office::ADDED_AT, u64);
question!(Held, office::HELD_AT, u64);

pub struct About;

impl Defines for About {
    type T = (u64, Reading<u64>);
    fn page() -> Page<(u64, Reading<u64>)> {
        page(
            head("About this office"),
            // The second number may be kept from a reader, so the page takes it as a reading: its line says why,
            // and the first line stays.
            read(&Added).zip(read(&Held).reading()),
            |(added, held)| {
                let held = match held {
                    Reading::Val { v } => format!("The office holds {v} things in all."),
                    Reading::Loading => "Loading…".to_owned(),
                    Reading::Error { e } => e.clone(),
                };
                view! { Div "about" [
                    view! { P "added" [format!("{added} tasks were ever added.")] },
                    view! { P "held" [held] },
                ] }
            },
        )
    }
}

/// The person's time zone, which the host says as minutes east of Greenwich.
#[derive(Clone, FromJson)]
#[serde(try_from = "i32")]
pub struct Zone(FixedOffset);

impl TryFrom<i32> for Zone {
    type Error = String;
    fn try_from(minutes: i32) -> Result<Self, String> {
        minutes
            .checked_mul(60)
            .and_then(FixedOffset::east_opt)
            .map(Self)
            .ok_or_else(|| format!("{minutes} minutes east of Greenwich is no time zone"))
    }
}

/// What a person is told while the office cannot be reached and the page shows what it last said.
fn last_said(since: i64, Zone(zone): &Zone) -> String {
    chrono::DateTime::from_timestamp_millis(since).map_or_else(
        || "The office cannot be reached. This is what it last said.".to_owned(),
        |at| {
            format!(
                "The office cannot be reached. This is what it said at {}.",
                at.with_timezone(zone).format("%H:%M")
            )
        },
    )
}

/// The office's chrome: every standing of the page sits in the shell, under the page's title.
pub struct Chrome;

impl Frame for Chrome {
    type Data = Zone;
    fn draw(zone: &Zone, head: Head<Again>, standing: Standing<Node<Again>>) -> Node<Again> {
        let under = match standing {
            Standing::Shown(body) => body,
            Standing::Behind { body, since } => {
                view! { Div "behind" [view! { P "since" [last_said(since, zone)] }, body] }
            }
            Standing::Loading => view! { P "loading" ["Loading…"] },
            Standing::Refused { words } => view! { Div "refused" [
                view! { P "words" [words] },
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
