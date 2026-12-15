//! The laws of `components::laws`, run over `Choice`, `Toggle`, `Button` and the placed forms.

use components::laws::{
    draw_is_idempotent, events_are_taken, expanded_is_the_fold, field_is_named_and_said,
    presses_answer, required_is_lit_once, thumb_size,
};
use components::{
    Availability, Became, Button, Checkbox, Choice, Chosen, Component, Disclosure, Fold, Folds,
    Header, Out, PlacedChoice, PlacedToggle, Press, Pressed, Role, Switch, Tick, Toggle,
};
use components::{Case, Date, Field, Heard, Kind, Said, Typed};
use proptest::prelude::*;
use std::collections::BTreeMap;
use std::num::{NonZeroU8, NonZeroU16};
use viewtree::Attr::{AriaControls, AriaExpanded, AriaLabel, Class, Data, Type};
use viewtree::node::{Never, el};
use viewtree::{Key, Tag};

fn words() -> impl Strategy<Value = Vec<String>> {
    proptest::collection::btree_set("[a-z]{1,6}", 1..6).prop_map(|s| s.into_iter().collect())
}

fn availability() -> impl Strategy<Value = Availability> {
    prop_oneof![
        Just(Availability::Ready),
        Just(Availability::Pending),
        "[a-z ]{1,12}".prop_map(Availability::Unavailable),
    ]
}

fn switch() -> impl Strategy<Value = Switch> {
    prop_oneof![Just(Switch::Off), Just(Switch::On)]
}

fn fold() -> impl Strategy<Value = Fold> {
    prop_oneof![Just(Fold::Shut), Just(Fold::Open)]
}

/// Folds over keys 0..6, which `Folds<u8, 8>` always has room for.
fn sets() -> impl Strategy<Value = Vec<(u8, Fold)>> {
    proptest::collection::vec((0u8..6, fold()), 0..12)
}

fn folds(sets: &[(u8, Fold)]) -> Folds<u8, 8> {
    let mut folds = Folds::new();
    for &(key, want) in sets {
        assert!(folds.set(key, want).is_ok());
    }
    folds
}

/// Whether `key` was set: an unset key reads whatever default it is asked with.
fn is_set(folds: &Folds<u8, 8>, key: u8) -> bool {
    folds.of(&key, Fold::Shut) == folds.of(&key, Fold::Open)
}

fn day() -> impl Strategy<Value = Date> {
    (1u16..=9999, 1u8..=12, 1u8..=28).prop_map(|(y, m, d)| {
        Date::parse(&format!("{y:04}-{m:02}-{d:02}")).expect("a day of every month")
    })
}

fn most() -> impl Strategy<Value = Option<NonZeroU16>> {
    proptest::option::of((1u16..=400).prop_map(|n| NonZeroU16::new(n).expect("n is at least 1")))
}

fn kind() -> impl Strategy<Value = Kind> {
    prop_oneof![
        most().prop_map(|most| Kind::Line { most }),
        (1u8..=9).prop_map(|n| Kind::Lines {
            most: NonZeroU8::new(n).expect("n is at least 1")
        }),
        most().prop_map(|most| Kind::Search { most }),
        (
            prop_oneof![Just(Case::AsTyped), Just(Case::Capitals)],
            most()
        )
            .prop_map(|(case, most)| Kind::Verbatim { case, most }),
        proptest::option::of(day()).prop_map(|min| Kind::Day { min }),
    ]
}

fn said() -> impl Strategy<Value = Said> {
    prop_oneof![Just(Said::Quiet), "[a-z ]{1,20}".prop_map(Said::Refused)]
}

fn tick() -> impl Strategy<Value = Tick> {
    prop_oneof![Just(Tick::Off), Just(Tick::On), Just(Tick::Mixed)]
}

fn role() -> impl Strategy<Value = Role> {
    prop_oneof![Just(Role::Pressed), Just(Role::Switch)]
}

/// A choice over `words`, and which of them is chosen: none, when it is optional and `at` is past the end.
fn choice(words: &[String], at: usize, required: bool) -> (Choice<String>, Option<String>) {
    let chosen = words
        .get(at % (words.len() + usize::from(!required)))
        .cloned();
    let state = match (&chosen, required) {
        (Some(c), true) => Chosen::Required(c.clone()),
        (c, _) => Chosen::Optional(c.clone()),
    };
    let options = words.iter().map(|w| (w.clone(), w.as_str().into()));
    (Choice::new("which", state, options), chosen)
}

proptest! {
    #[test]
    fn a_choice_obeys_the_laws(words in words(), at in 0usize..8, required in any::<bool>()) {
        let (c, chosen) = choice(&words, at, required);
        draw_is_idempotent::<Choice<String>>(&(), &c);
        presses_answer::<Choice<String>>(&(), &c);
        thumb_size(&Choice::view(&(), &c));
        let taken = events_are_taken::<Choice<String>>(&(), &c);
        // A handler for each option but the chosen one of a required choice, and each says what it chose.
        let handlers = words.len() - usize::from(required);
        prop_assert_eq!(taken.len(), handlers);
        for outs in &taken {
            prop_assert_eq!(outs.len(), 1);
        }
        if required {
            required_is_lit_once(&c, chosen.as_ref().expect("a required choice has a value"));
        } else if let Some(ch) = chosen {
            // Picking the lit one of an optional choice clears it.
            prop_assert_eq!(
                Choice::step(&mut (), &c, components::Pick(ch)),
                vec![Out::Cleared]
            );
        }
    }

    #[test]
    fn a_field_obeys_the_laws(
        kind in kind(),
        said in said(),
        hint in proptest::option::of("[A-Z][a-z ]{1,20}"),
        prompt in proptest::option::of("[A-Z][a-z ]{1,20}"),
        text in "[a-z \n]{0,40}",
    ) {
        let mut field = Field::new("when", "When", kind, text.clone()).said(said.clone());
        if let Some(hint) = hint {
            field = field.hint(hint);
        }
        if let Some(prompt) = &prompt {
            field = field.prompt(prompt.as_str());
        }
        draw_is_idempotent::<Field>(&(), &field);
        presses_answer::<Field>(&(), &field);
        let view = Field::view(&(), &field);
        thumb_size(&view);
        field_is_named_and_said(&view, &said, prompt.as_deref(), kind);
        prop_assert_eq!(events_are_taken::<Field>(&(), &field), vec![vec![Heard::Typed(Typed(String::new()))]]);
        // Plain Enter and Escape are heard from a one-line kind and from no other; a key with a modifier, or any other
        // key, is heard from none.
        let one_line = matches!(
            kind,
            Kind::Line { .. } | Kind::Search { .. } | Kind::Verbatim { .. }
        );
        let heard = |name: &str, shift: bool| {
            let key = Key { name: name.into(), ctrl: false, meta: false, shift, words: String::new() };
            let print = key.print();
            Field::view(&(), &field)
                .answers(&print)
                .into_iter()
                .flat_map(|ev| Field::step(&mut (), &field, ev))
                .filter(|h| *h != Heard::Typed(Typed(print.clone())))
                .collect::<Vec<_>>()
        };
        prop_assert_eq!(heard("Enter", false), if one_line { vec![Heard::Enter] } else { vec![] });
        prop_assert_eq!(heard("Escape", false), if one_line { vec![Heard::Escape] } else { vec![] });
        prop_assert_eq!(heard("Enter", true), vec![]);
        prop_assert_eq!(heard("a", false), vec![]);
    }

    /// A day is read once: what reads prints as it was written, and a day of the calendar always reads.
    #[test]
    fn a_day_reads_only_what_it_prints_back(words in "[0-9]{0,4}-?[0-9]{0,2}-?[0-9]{0,2}", day in day()) {
        if let Some(read) = Date::parse(&words) {
            prop_assert_eq!(read.to_string(), words);
        }
        prop_assert_eq!(Date::parse(&day.to_string()), Some(day));
    }

    #[test]
    fn a_toggle_obeys_the_laws(role in role(), state in switch()) {
        let t = Toggle::new(role, "Waiting", state);
        draw_is_idempotent::<Toggle>(&(), &t);
        presses_answer::<Toggle>(&(), &t);
        thumb_size(&Toggle::view(&(), &t));
        let taken = events_are_taken::<Toggle>(&(), &t);
        prop_assert_eq!(taken, vec![vec![Became(state.flip())]]);
        prop_assert_eq!(Toggle::step(&mut (), &t, Press), vec![Became(state.flip())]);
    }

    /// Two presses of a toggle, the page taking each answer, are the identity.
    #[test]
    fn two_presses_are_the_identity(role in role(), state in switch()) {
        let press = |s| {
            let Became(next) = Toggle::step(&mut (), &Toggle::new(role, "Waiting", s), Press)
                .pop()
                .expect("a press answers");
            next
        };
        prop_assert_eq!(press(press(state)), state);
    }

    #[test]
    fn a_checkbox_obeys_the_laws(state in tick()) {
        let c = Checkbox::new("All", state);
        draw_is_idempotent::<Checkbox>(&(), &c);
        presses_answer::<Checkbox>(&(), &c);
        thumb_size(&Checkbox::view(&(), &c));
        let taken = events_are_taken::<Checkbox>(&(), &c);
        prop_assert_eq!(taken, vec![vec![Became(state.pressed())]]);
    }

    /// A press on a mixed box gives On, and on a whole one is the toggle's: two presses are the identity.
    #[test]
    fn a_checkbox_press_makes_mixed_whole_and_otherwise_flips(state in switch()) {
        let press = |t| Checkbox::step(&mut (), &Checkbox::new("All", t), Press);
        prop_assert_eq!(press(Tick::Mixed), vec![Became(Switch::On)]);
        let Became(once) = press(state.into())[0];
        let Became(twice) = press(once.into())[0];
        prop_assert_eq!(twice, state);
    }

    #[test]
    fn a_button_obeys_the_laws(availability in availability()) {
        let ready = availability == Availability::Ready;
        let b = Button::new("Save", availability);
        draw_is_idempotent::<Button>(&(), &b);
        thumb_size(&Button::view(&(), &b));
        // The press comes from the gesture, so the view holds no handler.
        prop_assert!(events_are_taken::<Button>(&(), &b).is_empty());
        let out = Button::step(&mut (), &b, Press);
        prop_assert_eq!(out, if ready { vec![Pressed] } else { vec![] });
    }

    #[test]
    fn the_placed_forms_take_the_thumb_size(words in words(), at in 0usize..6, state in switch(), role in role()) {
        let chosen = Chosen::Required(words[at % words.len()].clone());
        let options = words.iter().map(|w| (w.clone(), w.as_str().into(), format!("#/{w}")));
        let choice = PlacedChoice::new("which", chosen, options);
        thumb_size(&choice.view::<()>());
        thumb_size(&PlacedToggle::new(role, "Waiting", state, "#/elsewhere").view::<()>());
    }

    #[test]
    fn a_disclosure_obeys_the_laws(fold in fold(), drawn in any::<bool>(), attributed in any::<bool>()) {
        let (header, name) = if drawn {
            let icon = el::<Never>(Tag::Span).set(Class, "icon").node();
            (Header::drawn("More", vec![icon]), Some("More"))
        } else {
            (Header::from("Details"), None)
        };
        // The first two are the page's own; the rest try to take the button's.
        let caller = [
            (Data("key"), "row-3"),
            (Data("field"), "head"),
            (AriaExpanded, "maybe"),
            (AriaControls, "elsewhere"),
            (AriaLabel, "Other"),
            (Type, "submit"),
        ];
        let mut d = Disclosure::new(header, fold, "details-body");
        if attributed {
            d = d.with_button(caller.iter().map(|&(a, v)| (a, v.to_owned())));
        }
        let kept: &[_] = if attributed { &caller[..2] } else { &[] };
        draw_is_idempotent::<Disclosure>(&(), &d);
        presses_answer::<Disclosure>(&(), &d);
        thumb_size(&Disclosure::view(&(), &d));
        prop_assert_eq!(events_are_taken::<Disclosure>(&(), &d), vec![vec![Press]]);
        expanded_is_the_fold(&Disclosure::view(&(), &d), fold, name, kept);
    }

    #[test]
    fn folds_follow_the_keys_that_still_name_something(
        sets in sets(),
        names in proptest::collection::btree_set(0u8..6, 0..6),
    ) {
        let before = folds(&sets);
        let mut after = before.clone();
        after.follow(names.iter().copied());
        // `set_ones` lists the model: each set key at its last fold, and only those `follow` kept.
        let mut model: BTreeMap<u8, Fold> = sets.iter().copied().collect();
        prop_assert_eq!(before.set_ones(), model.clone());
        model.retain(|key, _| names.contains(key));
        prop_assert_eq!(after.set_ones(), model);
        for key in 0u8..6 {
            prop_assert_eq!(is_set(&after, key), is_set(&before, key) && names.contains(&key));
            if is_set(&after, key) {
                prop_assert_eq!(after.of(&key, Fold::Shut), before.of(&key, Fold::Shut));
            }
        }
    }

    #[test]
    fn folds_restore_by_printed_key(sets in sets(), unparsable in "[a-z]{1,4}|300|-1") {
        let shown = folds(&sets);
        let names = shown.open_names();
        let mut restored = Folds::<u8, 8>::new();
        prop_assert!(restored.open_named(&names).is_ok());
        prop_assert_eq!(restored.open_names(), names.clone());
        prop_assert!(restored.open_named(vec![unparsable]).is_ok());
        prop_assert_eq!(restored.open_names(), Vec::<String>::new());
    }
}

#[test]
fn a_day_not_on_the_calendar_is_refused() {
    for words in [
        "2023-02-29",
        "2024-04-31",
        "2024-13-01",
        "0000-01-01",
        "2024-1-01",
        "+024-01-01",
        "2024-01-01-",
    ] {
        assert!(Date::parse(words).is_none(), "{words}");
    }
    assert!(Date::parse("2024-02-29").is_some());
}
