//! No sequence of messages takes the place outside the deck, and in a deck with a store none
//! leaves the place shown anywhere but at the last place the store sent. The host's answer about
//! the pages reads into a deck with each note on its page, and the address reads back what it
//! wrote and nothing else.

use std::num::NonZeroUsize;

use proptest::prelude::*;
use prosopon_slides::{Address, At, Deck, Located, Model, Msg, Number, Pages, Sharing, View};

fn deck(count: NonZeroUsize) -> Deck {
    Deck::new(count, [])
}

fn msg() -> impl Strategy<Value = Msg> {
    prop_oneof![
        Just(Msg::Next),
        Just(Msg::Back),
        any::<usize>().prop_map(|n| Msg::To(Number::of(n))),
        any::<usize>().prop_map(|n| Msg::Stored(Number::of(n))),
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

/// The deck's name, or none for a deck with no store.
fn sharing() -> impl Strategy<Value = Option<&'static str>> {
    proptest::option::of(prop_oneof![Just("a"), Just("deck-2"), Just("Deck_3")])
}

proptest! {
    #[test]
    fn the_place_stays_in_the_deck(
        address in proptest::option::of((sharing(), any::<usize>())),
        msgs in proptest::collection::vec(msg(), 0..40),
    ) {
        let hash = address.map_or_else(String::new, |(name, n)| match name {
            Some(name) => format!("#{name}/{}", Number::of(n).get()),
            None => format!("#{}", Number::of(n).get()),
        });
        let address = Address { hash, search: String::new() };
        let (mut model, _) = Model::start(&address);
        // The place a deck with a store shows, as the rule says: the address's, then the last the
        // store sent, as far as the deck goes.
        let mut shown = model.at().number();
        let mut deck: Option<Deck> = None;
        for m in msgs {
            match &m {
                Msg::Stored(number) => {
                    shown = deck.as_ref().map_or(*number, |d| d.place(*number).number());
                }
                Msg::Opened(opened) => {
                    shown = opened.place(shown).number();
                    deck = Some(opened.clone());
                }
                Msg::Next | Msg::Back | Msg::To(_) | Msg::Show(_) | Msg::Keys(_) | Msg::Failed(_) => {}
            }
            model.update(m);
            prop_assert!(inside(&model));
            if let Sharing::With(_) = model.sharing() {
                prop_assert_eq!(model.at().number(), shown);
            }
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
    let alone = Located {
        sharing: Sharing::Alone,
        number: seven,
    };
    assert_eq!(Sharing::Alone.href(seven), "#7");
    assert_eq!(Located::read("#7"), Some(alone));
    let Some(Located { sharing, .. }) = Located::read("#prosopon/7") else {
        panic!("a name and a number say a place");
    };
    assert_eq!(sharing.href(seven), "#prosopon/7");
    assert_eq!(
        Located::read("#prosopon/7").map(|at| at.number),
        Some(seven)
    );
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
        "#prosopon",
        "#prosopon/",
        "#/7",
        "#prosopon/x",
        "#prosopon/7/8",
        "#pro sopon/7",
        "#prosopon/+7",
    ] {
        assert_eq!(Located::read(refused), None, "{refused:?}");
    }
    // Zero and the first slide's number name the same slide.
    assert_eq!(Located::read("#0").map(|at| at.number.index()), Some(0));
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
