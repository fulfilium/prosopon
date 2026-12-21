//! The About page: words, and two numbers the office answers. It writes nothing, so it has no store and no clock.

use crate::office;
use viewtree::kit::para;
use viewtree::reads::{Defines, Page, page, read};
use viewtree::{question, view};

question!(Added, office::ADDED_AT, u64);
question!(Held, office::HELD_AT, u64);

pub struct About;

impl Defines for About {
    type T = (u64, u64);
    fn page() -> Page<(u64, u64)> {
        page(read(&Added).zip(read(&Held)), |&(added, held)| {
            view! { Div "about" [
                para("title", "About this office"),
                para("added", format!("{added} tasks were ever added.")),
                para("held", format!("The office holds {held} things in all.")),
            ] }
        })
    }
}
