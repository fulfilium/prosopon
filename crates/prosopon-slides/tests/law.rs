//! No sequence of messages takes the place outside the deck, and the address reads back what it
//! wrote and nothing else.

use proptest::prelude::*;
use prosopon_slides::{Deck, Model, Msg, Number, Slide, View};

fn slide() -> Slide {
    Slide {
        parts: Vec::new(),
        notes: String::new(),
    }
}

fn deck(count: usize) -> Deck {
    Deck::new(slide(), (1..count).map(|_| slide()).collect())
}

fn msg() -> impl Strategy<Value = Msg> {
    prop_oneof![
        Just(Msg::Next),
        Just(Msg::Back),
        any::<usize>().prop_map(|n| Msg::To(Number::of(n))),
        prop_oneof![Just(View::Audience), Just(View::Presenter)].prop_map(Msg::Show),
    ]
}

proptest! {
    #[test]
    fn the_place_stays_in_the_deck(
        count in 1usize..8,
        address in proptest::option::of(any::<usize>()),
        msgs in proptest::collection::vec(msg(), 0..40),
    ) {
        let (mut model, _) = Model::start(deck(count), address.map(Number::of));
        prop_assert!(model.place().index() < count);
        for m in msgs {
            model.update(m);
            prop_assert!(model.place().index() < count);
        }
    }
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
