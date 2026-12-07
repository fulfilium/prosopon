//! No sequence of messages takes the place outside the deck, the host's answer about the pages
//! reads into a deck with each note on its page, and the address reads back what it wrote and
//! nothing else.

use std::num::NonZeroUsize;

use proptest::prelude::*;
use prosopon_slides::{Address, At, Deck, Model, Msg, Number, Pages, View};

fn deck(count: NonZeroUsize) -> Deck {
    Deck::new(count, [])
}

fn msg() -> impl Strategy<Value = Msg> {
    prop_oneof![
        Just(Msg::Next),
        Just(Msg::Back),
        any::<usize>().prop_map(|n| Msg::To(Number::of(n))),
        prop_oneof![
            Just(View::Audience),
            Just(View::Presenter),
            Just(View::Remote)
        ]
        .prop_map(Msg::Show),
        (1usize..8).prop_filter_map("a deck has a page", |n| NonZeroUsize::new(n)
            .map(|count| Msg::Opened(deck(count)))),
    ]
}

fn inside(model: &Model) -> bool {
    match model.at() {
        At::Opening(_) => true,
        At::Open { deck, place } => place.index() < deck.count(),
    }
}

proptest! {
    #[test]
    fn the_place_stays_in_the_deck(
        address in proptest::option::of(any::<usize>()),
        msgs in proptest::collection::vec(msg(), 0..40),
    ) {
        let hash = address.map_or_else(String::new, |n| Number::of(n).href());
        let (mut model, _) = Model::start(&Address { hash, search: String::new() });
        for m in msgs {
            model.update(m);
            prop_assert!(inside(&model));
        }
    }
}

#[test]
fn the_pages_read_into_a_deck_with_each_note_on_its_page() {
    let read = |json: &str| {
        prodrome_json::from_slice::<Pages>(json.as_bytes())
            .map_err(|e| e.to_string())
            .and_then(Pages::deck)
    };
    let deck = read(
        r#"{"pages": 3, "metadata": [{"page": 3, "words": "c"}, {"page": 1, "words": "a"}, {"page": 3, "words": "d"}, {"page": 9, "words": "past the end"}]}"#,
    )
    .expect("three pages");
    let notes = |n: usize| deck.notes(deck.place(Number::of(n - 1))).to_vec();
    assert_eq!(deck.count(), 3);
    assert_eq!(notes(1), ["a"]);
    assert!(notes(2).is_empty());
    assert_eq!(notes(3), ["c", "d"]);
    assert!(read(r#"{"pages": 0, "metadata": []}"#).is_err());
}

#[test]
fn the_address_reads_back_what_it_wrote_and_nothing_else() {
    let seven = Number::of(6);
    assert_eq!(seven.href(), "#7");
    assert_eq!(Number::read("#7"), Some(seven));
    for refused in [
        "",
        "#",
        "7",
        "#+7",
        "# 7",
        "#7 ",
        "#-1",
        "#intro",
        "#99999999999999999999999",
    ] {
        assert_eq!(Number::read(refused), None, "{refused:?}");
    }
    // Zero and the first slide's number name the same slide.
    assert_eq!(Number::read("#0").map(Number::index), Some(0));
}

#[test]
fn the_query_opens_the_remote_and_nothing_else_does() {
    let view = |search: &str| {
        Address {
            hash: String::new(),
            search: search.to_owned(),
        }
        .view()
    };
    assert_eq!(view("?view=remote"), View::Remote);
    assert_eq!(view("?a=1&view=remote"), View::Remote);
    for audience in ["", "?", "?view=presenter", "?view=remotely", "view=remote"] {
        assert_eq!(view(audience), View::Audience, "{audience:?}");
    }
}
