//! Every press of the deck answers in each of its three views, also at the first page and at the last, where a press
//! that cannot move says why.

use std::num::NonZeroUsize;

use prosopon_slides::{Address, Deck, Model, Msg, Slides, View};
use viewtree::silent_presses;

fn open_in(view: View, number: usize) -> Model {
    let address = Address {
        hash: format!("#{number}"),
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
    let views = [
        ("audience", View::Audience),
        ("presenter", View::Presenter),
        ("remote", View::Remote),
    ];
    let silent = silent_presses::<Slides>(
        views
            .into_iter()
            .flat_map(|(name, view)| (1..=3).map(move |n| (name, open_in(view, n)))),
    );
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
