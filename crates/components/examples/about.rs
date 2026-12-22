//! The About page: words and two numbers that the server answers. It writes nothing, so it has no store.

use components::{Back, label, page as frame};
use viewtree::node::Never;
use viewtree::reads::{Defines, Page, page, read};
use viewtree::{question, view};

question!(Added, "/added", u64);
question!(Held, "/held", u64);

pub struct About;

impl Defines for About {
    type T = (u64, u64);
    fn page() -> Page<(u64, u64)> {
        page(read(&Added).zip(read(&Held)), |&(added, held)| {
            let body = view! { Div "about" [
                label::<Never>(format!("{added} tasks were ever added.")),
                label(format!("The office holds {held} things in all.")),
            ] };
            frame("About this office", Back::Nowhere, body)
        })
    }
}

fn main() {
    let _ = About::page();
}
