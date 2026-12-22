//! The About page: words and two numbers that the server answers. It writes nothing, so it has no store.

use components::label;
use viewtree::reads::{Defines, Page, head, page, read};
use viewtree::{question, view};
question!(Added, "/added", u64);
question!(Held, "/held", u64);

pub struct About;

impl Defines for About {
    type T = (u64, u64);
    fn page() -> Page<(u64, u64)> {
        page(
            head("About this office"),
            read(&Added).zip(read(&Held)),
            |&(added, held)| {
                view! { Div "about" [
                    label(format!("{added} tasks were ever added.")),
                    label(format!("The office holds {held} things in all.")),
                ] }
            },
        )
    }
}
fn main() {
    let _ = About::page();
}
