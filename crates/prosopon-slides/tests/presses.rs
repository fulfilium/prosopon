//! Every press of the deck answers in each of its three views, at a page with one before and one after it. At the
//! first page a press of Back, and at the last a press of Next, moves nothing and is silent; the deck's draw still
//! offers them, and this test does not look at those places.

use std::num::NonZeroUsize;

use prosopon_slides::{Address, Deck, Model, Msg, Slides, View};
use viewtree::silent_presses;

fn open_in(view: View) -> Model {
    let address = Address {
        hash: "#2".to_owned(),
        search: String::new(),
    };
    let (mut model, _) = Model::start(&address);
    model.update(Msg::Show(view));
    model.update(Msg::Opened(Deck::new(
        NonZeroUsize::new(3).expect("three is not zero"),
        [],
    )));
    model
}

#[test]
fn every_press_answers() {
    let silent = silent_presses::<Slides>([
        ("audience", open_in(View::Audience)),
        ("presenter", open_in(View::Presenter)),
        ("remote", open_in(View::Remote)),
    ]);
    assert!(
        silent.is_empty(),
        "{}",
        silent
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("\n")
    );
}
