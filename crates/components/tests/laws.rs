//! The laws of `components::laws`, run over the functions and the three layouts of an opening.

use components::laws::{
    a_list_keeps_the_run, a_wait_is_told_once, chips_press_what_is_lit, code_is_a_named_picture,
    draw_is_idempotent, entry_names_what_it_removes, every_form_has_the_mark, expanded_is_the_fold,
    field_is_named_and_said, film_has_its_shape, first_shows_a_prefix, home_marks_what_is_open,
    instant_is_its_moment, item_keeps_its_title_and_taps, layout_absent_is_nothing,
    layout_associates, layout_unit, mention_is_one_link, pile_says_why, places,
    required_is_lit_once, section_names_its_body, seen_once_and_heard_once,
    sentence_reads_in_order, slider_keeps_to_its_track, steps_cut_in_two_is_one_line,
    talk_is_its_messages, the_line_offers_what_the_page_does, thumb_size, waiting_is_the_button,
};
use components::{Above, Can, Here, Keyboard, Offers, Verb, bottom_line};
use components::{Answered, Empty, column, grouped, list, row, rows, waiting};
use components::{
    AnyKind, Case, Date, Days, Field, Heard, Keyed, Kind, Layout, Said, Typed, Unkeyed,
};
use components::{Application, Count, Listed, Opened, Panel};
use components::{Back, Matter, News, Topline, layers::LayerId};
use components::{Bubble, By, Content, Filling, Message, Reached, Tap, talk};
use components::{
    Chosen, Disclosure, Fold, Folds, Go, Leads, Press, Role, Shows, Switch, Tick, button,
    button_unavailable, button_waiting, checkbox, chips, choice, entry, home, label, mention,
    toggle, unfolds,
};
use components::{Places, Share, Sign, Steps, item, steps};
use components::{Sentence, Telling, link, sentence};
use components::{Track, slider};
use proptest::prelude::*;
use proptest::test_runner::TestCaseError;
use std::collections::BTreeMap;
use std::num::{NonZeroU8, NonZeroU16};
use std::time::Duration;
use viewtree::Attr::{AriaControls, AriaExpanded, AriaLabel, Class, Data, Type};
use viewtree::gap::Mark;
use viewtree::kit::Reading;
use viewtree::node::{Never, el};
use viewtree::optic::{All, Optic};
use viewtree::part::LIBRARY;
use viewtree::replica::Network;
use viewtree::still::{Still, still};
use viewtree::{Key, Moment, Node, Painter, Tag};

fn words() -> impl Strategy<Value = Vec<String>> {
    proptest::collection::btree_set("[a-z]{1,6}", 1..6).prop_map(|s| s.into_iter().collect())
}

fn switch() -> impl Strategy<Value = Switch> {
    prop_oneof![Just(Switch::Off), Just(Switch::On)]
}

fn fold() -> impl Strategy<Value = Fold> {
    prop_oneof![Just(Fold::Shut), Just(Fold::Open)]
}

fn matter() -> impl Strategy<Value = Matter> {
    use Matter::{Failed, NeedsYou, Nothing, UnderWay};
    prop_oneof![Just(Nothing), Just(UnderWay), Just(NeedsYou), Just(Failed)]
}

fn network() -> impl Strategy<Value = Network> {
    prop_oneof![Just(Network::Online), Just(Network::Offline)]
}

/// The two headers an opening may have.
#[derive(Debug, Clone, Copy)]
enum Head {
    Words,
    Drawn,
}

impl Head {
    fn header(self) -> Shows {
        match self {
            Head::Words => Shows::from("Details"),
            Head::Drawn => Shows::drawn(
                "More",
                vec![el::<Never>(Tag::Span).set(Class, "icon").node()],
            ),
        }
    }

    fn name(self) -> Option<&'static str> {
        match self {
            Head::Words => None,
            Head::Drawn => Some("More"),
        }
    }
}

fn head() -> impl Strategy<Value = Head> {
    prop_oneof![Just(Head::Words), Just(Head::Drawn)]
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

fn days() -> impl Strategy<Value = Days> {
    prop_oneof![
        Just(Days::ANY),
        day().prop_map(Days::since),
        day().prop_map(Days::until),
        (day(), day()).prop_filter_map("a last day before the first", |(a, b)| Days::between(a, b)),
    ]
}

fn day() -> impl Strategy<Value = Date> {
    (1u16..=9999, 1u8..=12, 1u8..=28).prop_map(|(y, m, d)| {
        Date::parse(&format!("{y:04}-{m:02}-{d:02}")).expect("a day of every month")
    })
}

fn most() -> impl Strategy<Value = Option<NonZeroU16>> {
    proptest::option::of((1u16..=400).prop_map(|n| NonZeroU16::new(n).expect("n is at least 1")))
}

fn kind() -> impl Strategy<Value = AnyKind> {
    prop_oneof![
        most().prop_map(|most| Keyed::Line { most }.into()),
        most().prop_map(|most| Keyed::Search { most }.into()),
        most().prop_map(|most| Keyed::Digits { most }.into()),
        (
            prop_oneof![Just(Case::AsTyped), Just(Case::Capitals)],
            most()
        )
            .prop_map(|(case, most)| Keyed::Verbatim { case, most }.into()),
        (1u8..=9).prop_map(|n| Unkeyed::Lines {
            most: NonZeroU8::new(n).expect("n is at least 1")
        }
        .into()),
        days().prop_map(|days| Unkeyed::Day(days).into()),
    ]
}

fn said() -> impl Strategy<Value = Said> {
    prop_oneof![
        Just(Said::Quiet),
        "[a-z ]{1,20}".prop_map(Said::Unfit),
        "[a-z ]{1,20}".prop_map(Said::Refused),
    ]
}

fn tick() -> impl Strategy<Value = Tick> {
    prop_oneof![Just(Tick::Off), Just(Tick::On), Just(Tick::Mixed)]
}

fn role() -> impl Strategy<Value = Role> {
    prop_oneof![Just(Role::Pressed), Just(Role::Switch)]
}

/// A choice over `words` whose options send their own word, and which of them is chosen: none, when it is optional and
/// `at` is past the end.
fn choice_of(words: &[String], at: usize, required: bool) -> (Node<String>, Option<String>) {
    let chosen = words
        .get(at % (words.len() + usize::from(!required)))
        .cloned();
    let state = match (&chosen, required) {
        (Some(c), true) => Chosen::Required(c.clone()),
        (c, _) => Chosen::Optional(c.clone()),
    };
    let options = words.iter().map(|w| (w.clone(), w.as_str().into()));
    (
        choice("which", &state, options, |w| Go::Act(w.clone())),
        chosen,
    )
}

/// What a field is drawn from, beside its kind.
struct Shown {
    said: Said,
    hint: Option<String>,
    prompt: Option<String>,
    text: String,
}

/// The laws of a field of one kind: `typed` is what typing makes, and `keys` what a plain `Enter` and `Escape` make.
/// A key with a modifier, or any other key, is heard from no kind.
fn field_obeys<K: Kind>(
    kind: K,
    shown: Shown,
    typed: fn(String) -> K::Heard,
    keys: [Option<K::Heard>; 2],
) -> Result<(), TestCaseError>
where
    K::Heard: Clone + PartialEq,
{
    let mut field = Field::new("when", "When", kind, shown.text).said(shown.said.clone());
    if let Some(hint) = shown.hint {
        field = field.hint(hint);
    }
    if let Some(prompt) = &shown.prompt {
        field = field.prompt(prompt.as_str());
    }
    draw_is_idempotent(|| components::field(&field, |h| h));
    let view = components::field(&field, |h| h);
    thumb_size(&view);
    field_is_named_and_said(&view, &shown.said, shown.prompt.as_deref(), kind.into());
    prop_assert_eq!(view.answers(""), vec![typed(String::new())]);
    let heard = |name: &str, shift: bool| {
        let key = Key {
            name: name.into(),
            ctrl: false,
            meta: false,
            shift,
            words: String::new(),
        };
        let print = key.print();
        view.answers(&print)
            .into_iter()
            .filter(|h| *h != typed(print.clone()))
            .collect::<Vec<_>>()
    };
    let [enter, escape] = keys;
    prop_assert_eq!(heard("Enter", false), Vec::from_iter(enter));
    prop_assert_eq!(heard("Escape", false), Vec::from_iter(escape));
    prop_assert_eq!(heard("Enter", true), vec![]);
    prop_assert_eq!(heard("a", false), vec![]);
    Ok(())
}

proptest! {
    #[test]
    fn a_choice_obeys_the_laws(words in words(), at in 0usize..8, required in any::<bool>()) {
        let (view, chosen) = choice_of(&words, at, required);
        draw_is_idempotent(|| choice_of(&words, at, required).0);
        thumb_size(&view);
        // A handler for each option but the chosen one of a required choice, and each sends its own word.
        let handlers = words.len() - usize::from(required);
        let acts = view.answers("");
        prop_assert_eq!(acts.len(), handlers);
        prop_assert!(acts.iter().all(|w| words.contains(w)));
        if required {
            required_is_lit_once(&view, words.len());
            prop_assert!(!acts.contains(chosen.as_ref().expect("a required choice has a value")));
        } else if let Some(ch) = chosen {
            // The lit one of an optional choice still has its handler: the page's act for it clears.
            prop_assert!(acts.contains(&ch));
        }
    }

    #[test]
    fn chips_are_pressed_as_lit(words in words(), mask in 0u8..32) {
        let lit: Vec<bool> = (0..words.len()).map(|i| mask & (1 << i) != 0).collect();
        let set = words.iter().zip(&lit).filter(|&(_, on)| *on).map(|(w, _)| w.clone()).collect();
        let options = words.iter().map(|w| (w.clone(), w.as_str().into()));
        let view = chips("which", &set, options, |w| Go::Act(w.clone()));
        chips_press_what_is_lit(&view, &lit);
        thumb_size(&view);
    }

    #[test]
    fn a_mention_is_one_link(words in "[a-z]{1,12}", behind in "[a-z]{1,12}", leads in proptest::bool::ANY) {
        let leads = if leads { Leads::To("#/x".into()) } else { Leads::Nowhere };
        let view = mention::<()>(words.as_str(), leads.clone(), behind.as_str());
        mention_is_one_link(&view, &words, &behind, &leads);
        thumb_size(&view);
    }

    #[test]
    fn home_marks_what_is_open_and_no_more(
        // For each application how many things it lists, and the open pages as (application, page), page 0 its own.
        listed in proptest::collection::vec(0..3usize, 0..4),
        pages in proptest::collection::vec((0..4usize, 0..5usize), 0..6),
        over in proptest::bool::ANY,
    ) {
        let href = |a: usize, p: usize| if p == 0 { format!("#/{a}") } else { format!("#/{a}/{p}") };
        let applications: Vec<Application> = listed.iter().enumerate().map(|(a, n)| Application {
            name: format!("app {a}"),
            href: href(a, 0),
            panel: Panel::Things {
                count: Count { shown: n.to_string(), said: format!("{n} of them") },
                things: (1..=*n).map(|p| Listed { name: format!("thing {p}"), href: href(a, p) }).collect(),
            },
        }).collect();
        let opened: Vec<Opened> = pages.iter().map(|&(a, p)| Opened {
            under: href(a, 0),
            page: Listed { name: format!("page {p}"), href: href(a, p) },
        }).collect();
        let over = if over { Fold::Open } else { Fold::Shut };
        let view = home("Applications", &applications, &opened, over, ());
        home_marks_what_is_open(&view, &applications, &opened);
        thumb_size(&view);
    }

    /// Links are drawn as links, and take the thumb size.
    #[test]
    fn a_choice_of_places_takes_the_thumb_size(words in words(), at in 0usize..6, state in switch(), role in role()) {
        let chosen = Chosen::Required(words[at % words.len()].clone());
        let options = words.iter().map(|w| (w.clone(), w.as_str().into()));
        let view = choice::<_, ()>("which", &chosen, options, |w| Go::Link(format!("#/{w}")));
        thumb_size(&view);
        thumb_size(&toggle::<()>(role, "Waiting", state, Go::Link("#/elsewhere".into())));
        prop_assert!(view.answers("").is_empty());
    }

    #[test]
    fn a_field_obeys_the_laws(
        kind in kind(),
        said in said(),
        hint in proptest::option::of("[A-Z][a-z ]{1,20}"),
        prompt in proptest::option::of("[A-Z][a-z ]{1,20}"),
        text in "[a-z \n]{0,40}",
    ) {
        let shown = Shown { said, hint, prompt, text };
        match kind {
            AnyKind::Keyed(k) => {
                let keys = [Some(Heard::Enter), Some(Heard::Escape)];
                field_obeys(k, shown, |words| Heard::Typed(Typed(words)), keys)?;
            }
            AnyKind::Unkeyed(k) => field_obeys(k, shown, Typed, [None, None])?,
        }
    }

    #[test]
    fn an_entry_is_a_field_and_what_removes_it(kind in proptest::option::of(1u16..80), said in said(), text in "[a-z ]{0,20}") {
        let lent = Field::new("line", "Ingredient", Keyed::Line { most: kind.and_then(std::num::NonZeroU16::new) }, text.clone()).said(said);
        let view = entry(&lent, |_| "typed", Go::Act("removed"));
        thumb_size(&view);
        let holds = if text.trim().is_empty() { "Ingredient" } else { text.trim() };
        entry_names_what_it_removes(&view, holds);
        prop_assert_eq!(view.answers(""), vec!["typed", "removed"]);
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
        let view = || toggle(role, "Waiting", state, Go::Act(state.flip()));
        draw_is_idempotent(view);
        thumb_size(&view());
        prop_assert_eq!(view().answers(""), vec![state.flip()]);
    }

    #[test]
    fn a_checkbox_obeys_the_laws(state in tick()) {
        let view = || checkbox("All", state, state.pressed());
        draw_is_idempotent(view);
        thumb_size(&view());
        prop_assert_eq!(view().answers(""), vec![state.pressed()]);
    }

    /// A press on a mixed box gives On, and on a whole one is the toggle's: two presses are the identity.
    #[test]
    fn a_checkbox_press_makes_mixed_whole_and_otherwise_flips(state in switch()) {
        prop_assert_eq!(Tick::Mixed.pressed(), Switch::On);
        prop_assert_eq!(Tick::from(Tick::from(state).pressed()).pressed(), state);
    }

    /// An available button has its one handler; an unavailable one has none and says why.
    #[test]
    fn a_button_obeys_the_laws(why in proptest::option::of("[a-z ]{1,12}")) {
        let view = || match &why {
            None => button("Save", Go::Act(())),
            Some(why) => button_unavailable("Save", why.as_str()),
        };
        draw_is_idempotent(view);
        thumb_size(&view());
        prop_assert_eq!(view().answers("").len(), usize::from(why.is_none()));
        prop_assert_eq!(label::<()>("Save").words(), "Save");
    }

    #[test]
    fn a_disclosure_obeys_the_laws(fold in fold(), head in head()) {
        let d = Disclosure::new(head.header(), fold, "details-body");
        let view = || d.drawn("", Press, Vec::new);
        draw_is_idempotent(view);
        thumb_size(&view());
        prop_assert_eq!(view().answers(""), vec![Press]);
    }

    #[test]
    fn an_item_that_unfolds_obeys_the_laws(fold in fold(), led in any::<bool>(), facts in words(), foot in any::<bool>()) {
        let tick = || checkbox("Done: Water the plants", Tick::Off, "tick");
        let later = || button("Not today", Go::Act("later"));
        let view = || {
            let item = unfolds(Disclosure::new("Water the plants", fold, "plants-body"));
            let item = if led { item.lead(tick()) } else { item };
            let item = facts.iter().fold(item, |item, fact| item.fact(fact, fact.as_str()));
            let item = if foot { item.foot(vec![later()]) } else { item };
            item.draw("flip", || vec![label("Two cans")])
        };
        draw_is_idempotent(view);
        thumb_size(&view());
        let said = [(led, "tick"), (true, "flip"), (foot, "later")];
        let said: Vec<_> = said.into_iter().filter_map(|(there, said)| there.then_some(said)).collect();
        prop_assert_eq!(view().answers(""), said);
    }

    #[test]
    fn no_width_hides_the_mark(matter in matter(), network in network(), mut words in words(), fold in fold()) {
        let forms = words.len();
        let longest = words.remove(0);
        let news = News::Said { matter, network, longest, shorter: words, aside: None };
        let view = || Topline::new(LayerId("panel"), news.clone(), fold, "flip").alone(Back::Nowhere, || label("Ada"));
        draw_is_idempotent(view);
        every_form_has_the_mark(&view(), forms);
    }

    /// The opening is one thing in each layout around it.
    #[test]
    fn every_layout_opens_by_the_same_law(head in head(), attributed in any::<bool>()) {
        // The first two are the page's own; the rest try to take the button's.
        let caller = [
            (Data("key"), "row-3"),
            (Data("field"), "head"),
            (AriaExpanded, "maybe"),
            (AriaControls, "elsewhere"),
            (AriaLabel, "Other"),
            (Type, "submit"),
        ];
        let (given, kept) = if attributed { (&caller[..], &caller[..2]) } else { (&[][..], &[][..]) };
        let opening = |fold| {
            Disclosure::new(head.header(), fold, "body")
                .with_button(given.iter().map(|&(a, v)| (a, v.to_owned())))
        };
        expanded_is_the_fold(|fold, body| opening(fold).drawn("", Press, body), head.name(), kept);
        let item = |fold| unfolds(opening(fold)).fact("due", "Due Friday");
        expanded_is_the_fold(|fold, body| item(fold).draw(Press, body), head.name(), kept);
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
fn a_waiting_button_and_the_button_that_follows_it_are_one_element() {
    let dial = Shows::drawn("Record", vec![el(Tag::Span).node()]);
    for shows in [Shows::from("Record"), dial] {
        waiting_is_the_button(button_waiting(shows.clone()), button(shows, Go::Act(())));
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

/// A run of labels under keys of its own, so runs made with different `side`s share no key.
fn run(side: &'static str) -> impl Strategy<Value = Layout<()>> {
    proptest::collection::vec("[a-z]{1,6}", 0..5).prop_map(move |words| {
        words
            .iter()
            .enumerate()
            .fold(Layout::empty(), |run, (i, w)| {
                run.with(format!("{side}{i}"), label(w.as_str()))
            })
    })
}

proptest! {
    #[test]
    fn layout_has_a_unit(a in run("a")) {
        layout_unit(&a);
    }

    #[test]
    fn layout_joins_associate(a in run("a"), b in run("b"), c in run("c")) {
        layout_associates(&a, &b, &c);
    }

    #[test]
    fn a_part_that_comes_or_goes_renames_no_other(a in run("a"), absent in 0usize..6) {
        layout_absent_is_nothing(&a.into_iter().collect::<Vec<_>>(), absent);
    }

    #[test]
    fn a_list_is_its_run(a in run("a")) {
        a_list_keeps_the_run(&a);
    }

    #[test]
    fn a_cut_list_shows_a_prefix(rows in proptest::collection::vec((0u8..9, "[a-z]{1,6}"), 0..12), n in 0usize..12) {
        let rows: Vec<_> = rows.into_iter().map(|(key, word)| (key.to_string(), label::<()>(word))).collect();
        first_shows_a_prefix(&rows, n, &());
    }

    #[test]
    fn a_section_is_a_heading_over_its_body(heading in "[a-z]{1,8}", a in run("a")) {
        section_names_its_body(&heading, &column(a));
    }
}

/// People by key, each with the team they are in.
type People = BTreeMap<u8, (String, u8)>;

fn people() -> impl Strategy<Value = People> {
    proptest::collection::btree_map(0u8..6, ("[a-b]", 0u8..2), 0..6)
}

fn plain(people: &People) -> Node<()> {
    list(
        &All::<People>::new(),
        people,
        Answered::In,
        0,
        "people",
        "No people yet.",
        &(),
        |_, (name, _), _, ()| label(name.as_str()),
        |k| format!("person-{k}"),
        |_, m: ()| m,
    )
}

fn teams(people: &People) -> Node<()> {
    grouped(
        &All::<People>::new(),
        people,
        Answered::In,
        0,
        "No people yet.",
        |_, (_, team)| *team,
        |team| format!("Team {team}"),
        &(),
        |_, (name, _), _, ()| label(name.as_str()),
        |k| format!("person-{k}"),
        |_, m: ()| m,
    )
}

/// What became of a message.
#[derive(Debug, Clone, Hash)]
enum Fate {
    Kept,
    Late,
    Refused(String),
}

impl Fate {
    fn mark(&self) -> Mark<'_> {
        match self {
            Fate::Kept => Mark::Quiet,
            Fate::Late => Mark::StillTrying,
            Fate::Refused(words) => Mark::Refused { words },
        }
    }
}

/// What a message holds, in each way there is to draw it. Every one has these words and no others.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Holds {
    Words(String),
    Card(String),
    Unfinished(String),
}

impl Content for Holds {
    type Act = ();
    fn drawn(&self) -> Bubble<()> {
        match self {
            Holds::Words(words) => Bubble::Words(words.clone()),
            Holds::Card(words) => Bubble::Drawn(button(words, Go::Act(()))),
            Holds::Unfinished(words) => Bubble::Growing(label(words)),
        }
    }
}

impl Holds {
    fn words(&self) -> &str {
        match self {
            Holds::Words(words) | Holds::Card(words) | Holds::Unfinished(words) => words,
        }
    }
}

fn holds() -> impl Strategy<Value = Holds> {
    let way = prop_oneof![
        Just(Holds::Words as fn(_) -> _),
        Just(Holds::Card as fn(_) -> _),
        Just(Holds::Unfinished as fn(_) -> _)
    ];
    (way, "[a-z]{1,9}").prop_map(|(way, words)| way(words))
}

type Told<S = Holds> = Vec<(Message<S>, Fate)>;

struct Talk;

impl<S: 'static> Optic<Told<S>> for Talk {
    type Key = usize;
    type Focus = (Message<S>, Fate);
    fn keys(&self, a: &Told<S>) -> Vec<usize> {
        (0..a.len()).collect()
    }
    fn at<'a>(&self, a: &'a Told<S>, key: &usize) -> Option<&'a (Message<S>, Fate)> {
        a.get(*key)
    }
    fn mark<'a>(&self, a: &'a Told<S>, key: &usize, _now: u64) -> Mark<'a> {
        a.get(*key).map_or(Mark::Quiet, |(_, fate)| fate.mark())
    }
}

fn told() -> impl Strategy<Value = Told> {
    let by = prop_oneof![
        Just(By::Me(Reached::Saved)),
        "[P-R]".prop_map(|words| By::Me(Reached::Further(words))),
        "[A-C]".prop_map(By::Other)
    ];
    let fate = prop_oneof![
        Just(Fate::Kept),
        Just(Fate::Late),
        "[a-z]{1,9}".prop_map(Fate::Refused)
    ];
    // Any instant: a device's clock may say that a message comes before the one it answers.
    let at = prop_oneof![any::<i64>(), 0..10_000_000i64].prop_map(viewtree::Moment);
    let message = (by, at, holds()).prop_map(|(by, at, said)| Message { by, at, said });
    proptest::collection::vec((message, fate), 0..12)
}

/// Whose a message is, however far it has got.
fn voice<S>(message: &Message<S>) -> Option<&str> {
    match &message.by {
        By::Me(_) => None,
        By::Other(name) => Some(name),
    }
}

fn spoken<S: Filling>(told: &Told<S>) -> Node<(usize, Tap<S::Act>)> {
    talk(
        &Talk,
        told,
        Answered::In,
        0,
        "No messages yet.",
        &(),
        |_, (message, _), ()| message.clone(),
        |n| format!("message-{n}"),
        |n, tap| (*n, tap),
    )
}

/// The same messages, each holding the bubble that its content draws.
fn already_drawn(told: &Told) -> Told<Bubble<()>> {
    told.iter()
        .map(|(message, fate)| {
            let Message { by, at, said } = message.clone();
            (
                Message {
                    by,
                    at,
                    said: said.drawn(),
                },
                fate.clone(),
            )
        })
        .collect()
}

/// A talk of `told` is its messages, draws once, has a row for each, and offers what each offers.
fn a_talk_of<S: Filling<Act = ()>>(told: &Told<S>, holds: &Told) -> Result<(), TestCaseError> {
    let marks = holds
        .iter()
        .map(|(message, fate)| (message.said.words(), fate.mark()))
        .collect::<Vec<_>>();
    if !told.is_empty() {
        talk_is_its_messages(&spoken(told), &marks);
    }
    draw_is_idempotent(|| spoken(told));
    // The rows of a talk are its messages: so what arrives waits as in any list.
    prop_assert_eq!(row_ids(&spoken(told)).len(), told.len());
    // What sends a message again names the message, and so does an act in one.
    let painter = Painter::start(spoken(told)).0;
    let taps = (1..400)
        .filter_map(|id| painter.message(id, viewtree::node::On::Click, String::new()))
        .collect::<Vec<_>>();
    let offered = holds.iter().enumerate().flat_map(|(n, (message, fate))| {
        let act = matches!(message.said, Holds::Card(_)).then_some((n, Tap::Said(())));
        let again = matches!(fate, Fate::Refused(_)).then_some((n, Tap::Again));
        act.into_iter().chain(again)
    });
    prop_assert_eq!(taps, offered.collect::<Vec<_>>());
    Ok(())
}

/// Each message as the talk frames it, without what stands in its bubble, and the bubble.
fn framed<M: Clone + std::fmt::Debug>(view: &Node<M>) -> Vec<(String, String)> {
    let mut rows = Vec::new();
    view.elements(&mut |_, e| {
        let class = e.attrs.iter().find(|(attr, _)| *attr == Class);
        if class.is_some_and(|(_, class)| class.starts_with(&LIBRARY.of("message"))) {
            let [over, bubble, under] = e.kids.nodes().collect::<Vec<_>>()[..] else {
                panic!("a message is what is over it, its bubble and what is under it")
            };
            let frame = format!("{:?} {over:?} {under:?}", e.attrs);
            rows.push((frame, format!("{bubble:?}")));
        }
    });
    rows
}

/// The class and the words of each element in each row.
fn drawn<M: Clone>(view: &Node<M>) -> Vec<Vec<(String, String)>> {
    let mut rows = Vec::new();
    view.elements(&mut |_, row| {
        if row.tag == viewtree::Tag::Li {
            let mut parts = Vec::new();
            let mut part = |_: &_, e: &viewtree::node::Element<M>| {
                let class = e
                    .attrs
                    .iter()
                    .find(|(attr, _)| *attr == viewtree::Attr::Class);
                let words = e.kids.nodes().map(Node::words).collect();
                parts.push((
                    class.map(|(_, class)| class.clone()).unwrap_or_default(),
                    words,
                ));
            };
            row.kids.nodes().for_each(|kid| kid.elements(&mut part));
            rows.push(parts);
        }
    });
    rows
}

/// The ids of the painted rows, in document order.
fn row_ids<M: Clone>(view: &Node<M>) -> Vec<u32> {
    let painter = Painter::start(view.clone()).0;
    (1..200)
        .filter(|id| !painter.window(None, &[*id]).paths().is_empty())
        .collect()
}

/// What the still law says of `news` in the place of `shown`, while the rows of `shown` that `mask` names are in view,
/// in a page that stands at its start or keeps the first of them in its place.
fn said_of(shown: &Node<()>, news: &Node<()>, mask: u8, scrolled: bool) -> Still {
    let seen: Vec<u32> = row_ids(shown)
        .into_iter()
        .enumerate()
        .filter(|(i, _)| mask >> i & 1 == 1)
        .map(|(_, id)| id)
        .collect();
    let anchor = seen.first().copied().filter(|_| scrolled);
    let window = Painter::start(shown.clone()).0.window(anchor, &seen);
    still(shown, news, &window)
}

proptest! {
    /// Only rows are rows: a list in a layout, under a heading and over a box and its button, waits exactly when the
    /// list waits by itself, and counts the same rows, whatever the parts around it become.
    #[test]
    fn a_layout_around_a_list_changes_nothing_the_still_law_says(
        shown in people(), news in people(), mask in any::<u8>(), heads in ["[a-b]", "[a-b]"], sends in any::<[bool; 2]>(),
        scrolled in any::<bool>(),
    ) {
        let page = |head: &str, people: &People, sends: bool| {
            let send = sends.then(|| button("Send", Go::Act(())));
            let write = Layout::empty().with("words", label(head)).with("send", send);
            column([("head", label(head)), ("list", plain(people)), ("write", row(write))])
        };
        prop_assert_eq!(
            said_of(&page(&heads[0], &shown, sends[0]), &page(&heads[1], &news, sends[1]), mask, scrolled),
            said_of(&plain(&shown), &plain(&news), mask, scrolled)
        );
    }

    /// The rows of a grouped list are its people, one each, and no group is one.
    #[test]
    fn a_group_is_not_a_row(shown in people()) {
        prop_assert_eq!(row_ids(&teams(&shown)).len(), shown.len());
    }

    /// Over a message stand its time, where an hour or more parts it from the one before, and its person's name, there and
    /// where another person begins. Names are for the eye when two others write.
    #[test]
    fn what_stands_over_a_message_follows_from_the_one_before_it(told in told()) {
        let others = told.iter().filter_map(|(m, _)| voice(m)).collect::<std::collections::BTreeSet<_>>();
        let expected = (0..told.len()).map(|i| {
            let (m, before) = (&told[i].0, i.checked_sub(1).map(|b| &told[b].0));
            let far = before.is_none_or(|b| (i128::from(b.at.0) - i128::from(m.at.0)).abs() >= 3_600_000);
            let begins = far || before.is_none_or(|b| voice(b) != voice(m));
            let name = match &m.by {
                By::Me(_) => (LIBRARY.of("unseen"), "You".to_owned()),
                By::Other(name) => (LIBRARY.of(if others.len() > 1 { "by" } else { "unseen" }), name.clone()),
            };
            (far, begins.then_some(name))
        });
        let shown = drawn(&spoken(&told)).into_iter().map(|row| (
            row.iter().any(|(class, _)| *class == LIBRARY.of("when")),
            row.into_iter().find(|(class, _)| *class == LIBRARY.of("by") || *class == LIBRARY.of("unseen")),
        ));
        prop_assert_eq!(shown.collect::<Vec<_>>(), expected.collect::<Vec<_>>());
    }

    /// What says how far a message has got stands once, under the last message it is true of.
    #[test]
    fn how_far_messages_have_got_is_said_once_at_the_last(told in told()) {
        let says = |(message, fate): &(Message<Holds>, Fate)| match (fate, &message.by) {
            (Fate::Late, _) => Some(viewtree::gap::STILL_TRYING.to_owned()),
            (Fate::Kept, By::Me(Reached::Further(words))) => Some(words.clone()),
            (Fate::Kept, By::Me(Reached::Saved) | By::Other(_)) | (Fate::Refused(_), _) => None,
        };
        let last = told.iter().enumerate().filter_map(|(n, m)| Some((says(m)?, n))).collect::<BTreeMap<_, _>>();
        let shown = drawn(&spoken(&told)).into_iter().enumerate().flat_map(|(n, row)| {
            row.into_iter().filter(|(class, _)| *class == LIBRARY.of("reached")).map(move |(_, words)| (words, n))
        }).collect::<Vec<_>>();
        prop_assert_eq!(shown.len(), last.len());
        prop_assert_eq!(shown.into_iter().collect::<BTreeMap<_, _>>(), last);
    }

    /// While the same people write, a message that comes changes what stands over no message but the one after it.
    #[test]
    fn a_message_that_comes_leaves_the_others_as_they_were(told in told(), at in any::<prop::sample::Index>()) {
        prop_assume!(!told.is_empty());
        let at = at.index(told.len());
        let mut fewer = told.clone();
        let (came, _) = fewer.remove(at);
        prop_assume!(voice(&came).is_none() || fewer.iter().any(|(m, _)| voice(m) == voice(&came)));
        // What the law above says of is left out.
        let rest = |told: &Told| {
            let mut rows = drawn(&spoken(told));
            for row in &mut rows {
                row.retain(|(class, _)| !["reached", "under", "message"].iter().any(|word| class.starts_with(&LIBRARY.of(word))));
            }
            rows
        };
        let (mut with, mut without) = (rest(&told), rest(&fewer));
        with.remove(at);
        if at < without.len() {
            with.remove(at);
            without.remove(at);
        }
        prop_assert_eq!(with, without);
    }

    /// What one message holds is in its own bubble alone: nothing over or under a message, and no other bubble, depends on it.
    #[test]
    fn what_a_message_holds_changes_its_own_bubble_alone(told in told(), at in any::<prop::sample::Index>(), said in holds()) {
        prop_assume!(!told.is_empty());
        let at = at.index(told.len());
        let mut other = told.clone();
        other[at].0.said = said;
        let (mut one, mut two) = (framed(&spoken(&told)), framed(&spoken(&other)));
        one[at].1.clear();
        two[at].1.clear();
        prop_assert_eq!(one, two);
    }

    /// Words among other content are drawn as in a talk of words.
    #[test]
    fn words_are_drawn_the_same_in_every_talk(told in told()) {
        let plain = told.iter().map(|(message, fate)| {
            let Message { by, at, said } = message.clone();
            (Message { by, at, said: said.words().to_owned() }, fate.clone())
        }).collect::<Told<String>>();
        let words = told.into_iter().map(|(message, fate)| {
            let Message { by, at, said } = message;
            (Message { by, at, said: Holds::Words(said.words().to_owned()) }, fate)
        }).collect::<Told>();
        prop_assert_eq!(framed(&spoken(&plain)), framed(&spoken(&words)));
    }

    /// A talk holds each message once, in order, whoever wrote it and whenever, and says what became of it.
    #[test]
    fn a_talk_draws_its_messages(told in told()) {
        a_talk_of(&told, &told)?;
        a_talk_of(&already_drawn(&told), &told)?;
    }

    /// Drawing what the messages hold first gives the same talk, so each law of a talk of content is one of a talk of bubbles.
    #[test]
    fn a_talk_of_drawn_bubbles_is_the_talk_of_their_contents(told in told()) {
        // `map` draws every lazy part, so the two are compared as they are painted.
        let whole = |view: Node<(usize, Tap<()>)>| format!("{:?}", view.map(|tap| tap));
        prop_assert_eq!(whole(spoken(&already_drawn(&told))), whole(spoken(&told)));
    }

    /// Law 5: a pile that waits or is empty is one status region with words; a pile with rows has none.
    #[test]
    fn a_pile_without_rows_says_why(empty in "[A-Za-z]{1,12}", items in proptest::collection::btree_map(0u8..9, "[a-z]{1,6}", 1..5)) {
        let draw = |answered, items: &BTreeMap<u8, String>| {
            list(
                &All::<BTreeMap<u8, String>>::new(),
                items,
                answered,
                0,
                "things",
                empty.as_str(),
                &(),
                |_, name, _, ()| label(name.as_str()),
                |k| format!("thing-{k}"),
                |_, m: ()| m,
            )
        };
        let none = BTreeMap::new();
        pile_says_why(&draw(Answered::Waiting, &items), &draw(Answered::In, &none), &draw(Answered::In, &items));
    }

    /// A wait says its words once, in a status line that is not busy.
    #[test]
    fn a_wait_is_told_once_to_a_reader(said in "[A-Za-z]{1,12}") {
        a_wait_is_told_once(&waiting::<()>(said.as_str()), &said);
    }

    /// A press is named by what it shows, first, and by its row's title.
    #[test]
    fn a_press_is_named_by_its_label_and_its_title(title in "[A-Za-z ]{0,12}", label_words in "[A-Za-z]{1,8}") {
        let row = item(title.as_str()).press(&label_words, ()).draw(Mark::Quiet);
        let mut names = Vec::new();
        row.elements(&mut |_, e| {
            names.extend(e.attrs.iter().filter(|(a, _)| *a == AriaLabel).map(|(_, name)| name.clone()));
        });
        prop_assert_eq!(names.len(), 1);
        prop_assert!(names[0].starts_with(&label_words), "{}", names[0]);
        prop_assert!(names[0].contains(&title), "{}", names[0]);
    }

    /// Rows that a page drew itself are a list: with nothing, both show the same for the same answer and `Empty`.
    #[test]
    fn rows_and_a_list_show_nothing_alike(words in "[A-Za-z]{1,12}", press in proptest::option::of("[A-Za-z]{1,8}")) {
        let empty = || match &press {
            None => Empty::<()>::from(words.as_str()),
            Some(press) => Empty::Press(words.clone(), press.as_str().into(), Go::Link("#/".into())),
        };
        for answered in [Answered::Waiting, Answered::In] {
            let listed = list(
                &All::<BTreeMap<u8, String>>::new(), &BTreeMap::new(), answered, 0, "things", empty(),
                &(), |_, name: &String, _, ()| label::<()>(name.as_str()), |k| format!("thing-{k}"), |_, m: ()| m,
            );
            let drawn = rows(Vec::<(String, Node<()>)>::new()).answered(answered, empty());
            prop_assert_eq!(format!("{listed:?}"), format!("{drawn:?}"));
        }
    }

    /// Law 6: an item keeps its elements, keys, title and taps quiet, still trying and refused.
    #[test]
    fn an_item_keeps_its_title_and_taps_under_every_mark(
        title in "[a-z]{0,8}", state in "[a-z]{0,8}", press in "[a-z]{1,8}", refused in "[a-z]{0,20}",
    ) {
        item_keeps_its_title_and_taps(
            |mark| item(components::Title::new(&title).when(&*state).facts([&state])).measured(&state, Share::FULL).opens(components::Go::Act("open")).press(&press, "press").draw(mark),
            &refused,
        );
    }
}

proptest! {
    #[test]
    fn an_instant_is_its_moment(millis in any::<i64>()) {
        let view = || components::instant::<()>(viewtree::Moment(millis));
        instant_is_its_moment(&view(), viewtree::Moment(millis));
        draw_is_idempotent(view);
    }
}

proptest! {
    #[test]
    fn a_code_is_a_named_picture(text in "\\PC{0,300}", words in "[a-z ]{1,20}") {
        let held = components::Code::of(&text).map_err(|_| TestCaseError::fail("a short text fits"))?;
        let view = || components::code::<()>(&held, &words);
        code_is_a_named_picture(&view(), &words);
        draw_is_idempotent(view);
    }
}

proptest! {
    #[test]
    fn a_word_in_a_picture_is_had_once(word in "[a-z]{1,12}") {
        let picture = || components::seen_only::<()>(el(Tag::Span).child(word.as_str()));
        for heard in [components::heard_only(word.as_str()), components::heard_news(word.as_str())] {
            seen_once_and_heard_once(&el(Tag::Div).child(picture()).child(heard).node(), &word);
        }
    }
}

fn number() -> impl Strategy<Value = i32> {
    prop_oneof![any::<i32>(), -20..20, Just(i32::MIN), Just(i32::MAX)]
}

proptest! {
    #[test]
    fn a_slider_keeps_to_its_track(low in number(), high in number(), step in prop_oneof![any::<u32>(), 0u32..6], at in number(), said in number()) {
        let long = i64::from(high) - i64::from(low);
        match Track::of(low, high, step) {
            None => prop_assert!(step == 0 || long <= 0 || long % i64::from(step) != 0),
            Some(track) => {
                let view = || slider("Loudness", track, at, "some", |slid| slid);
                slider_keeps_to_its_track(&view(), (low, high, step), said);
            }
        }
    }
}

proptest! {
    #[test]
    fn a_film_has_its_shape(wide in any::<u16>(), high in any::<u16>(), label in "[a-z ]{1,20}") {
        let source = "/films/tide.mp4";
        match components::Shape::of(wide, high) {
            None => prop_assert!(wide == 0 || high == 0),
            Some(shape) => {
                let view = || components::film::<()>(source, &label, shape);
                film_has_its_shape(&view(), source, &label, &format!("{wide} / {high}"));
                draw_is_idempotent(view);
            }
        }
    }
}

fn share() -> impl Strategy<Value = Share> {
    (0u8..=8).prop_map(|eighths| Share::clamped(f64::from(eighths) / 8.0))
}

/// Shares held for a time, which is often none.
fn stretches() -> impl Strategy<Value = Vec<(Share, u64)>> {
    proptest::collection::vec((share(), 0u64..4), 1..12)
}

fn path(stretches: &[(Share, u64)]) -> Option<Steps> {
    let levels = stretches
        .iter()
        .map(|(share, held)| Steps::level(*share, Duration::from_millis(*held)));
    levels.reduce(Steps::then)
}

fn drawn_path(line: &Steps) -> Node<()> {
    let bands = [("low", Share::EMPTY), ("high", Share::clamped(0.5))];
    steps(line, bands, [("a", "then"), ("b", "now")], "It moved.")
}

proptest! {
    /// Law 1 of a line that steps: cut at an event or inside a stretch, it is the same line.
    #[test]
    fn a_line_cut_in_two_is_the_same_line(before in stretches(), at in (share(), 0u64..4, 0u64..4), after in stretches()) {
        let (share, first, rest) = at;
        let whole = [before.clone(), vec![(share, first + rest)], after.clone()].concat();
        let sides = [[before, vec![(share, first)]].concat(), [vec![(share, rest)], after].concat()];
        let whole = path(&whole).ok_or_else(|| TestCaseError::fail("a line"))?;
        let cut = sides.iter().filter_map(|side| path(side)).reduce(Steps::then);
        let cut = cut.ok_or_else(|| TestCaseError::fail("a line"))?;
        prop_assert_eq!(&whole, &cut);
        steps_cut_in_two_is_one_line(&drawn_path(&whole), &drawn_path(&cut), "It moved.");
    }

    /// Law 2: every change of the share is drawn, also one that is held for no time, and nothing else is.
    #[test]
    fn a_line_steps_at_each_change(stretches in stretches()) {
        let line = path(&stretches).ok_or_else(|| TestCaseError::fail("a line"))?;
        let mut shares: Vec<String> = stretches.iter().map(|(share, _)| share.get().to_string()).collect();
        shares.dedup();
        let drawn = places(&drawn_path(&line)).into_iter();
        let drawn: Vec<String> = drawn.filter(|(class, _)| *class == LIBRARY.of("stretch")).map(|(_, at)| at).collect();
        prop_assert_eq!(drawn, shares);
    }

    /// A bar is drawn for a share that is there and for no other, a mark at its value has the bar's own place, and a
    /// scale stands where something is on it or can still come.
    #[test]
    fn a_measured_row_draws_what_is_known(
        at in share(),
        bar in prop_oneof![
            Just(Reading::Loading),
            Just(Reading::Error { e: "no answer".to_owned() }),
            share().prop_map(|v| Reading::Val { v }),
        ],
        marked in any::<bool>(),
    ) {
        let places_of = Places::from(bar.clone());
        let places_of = if marked { places_of.with(Sign::Against, at) } else { places_of };
        let view = item::<()>("Ada").measured("so much", places_of).draw(Mark::Quiet);
        let value = match &bar {
            Reading::Val { v } => Some(*v),
            Reading::Loading | Reading::Error { .. } => None,
        };
        let drawn: Vec<(String, String)> = value
            .map(|v| ("place bar", v))
            .into_iter()
            .chain(marked.then_some(("place against", at)))
            .map(|(class, at)| (LIBRARY.of(class), at.get().to_string()))
            .collect();
        prop_assert_eq!(places(&view), drawn);
        let held = marked || !matches!(bar, Reading::Error { .. });
        let mut scales = 0;
        view.elements(&mut |_, e| scales += usize::from(e.attrs.iter().any(|(a, v)| *a == Class && *v == LIBRARY.of("scale"))));
        prop_assert_eq!(scales > 0, held);
    }
}

/// One part of a sentence.
#[derive(Debug, Clone)]
enum Part {
    Words(String),
    Link(String, String),
    Instant(i64),
}

/// Parts with punctuation and spaces in their words, so a line has places to break and places it must not.
fn parts() -> impl Strategy<Value = Vec<Part>> {
    let words = "[a-z ,.()'/]{0,8}";
    let part = prop_oneof![
        words.prop_map(Part::Words),
        (words, "#[a-z]{1,4}").prop_map(|(words, to)| Part::Link(words, to)),
        (0..2_000_000_000_000_i64).prop_map(Part::Instant),
    ];
    proptest::collection::vec(part, 0..5)
}

proptest! {
    #[test]
    fn a_sentence_reads_as_its_words_in_order(drawn in parts()) {
        let said: Sentence = drawn
            .iter()
            .map(|part| match part {
                Part::Words(words) => words.as_str().into(),
                Part::Link(words, to) => link(words.as_str(), to.as_str()),
                Part::Instant(moment) => Moment(*moment).into(),
            })
            .collect();
        let view = sentence::<()>(Telling::Read, said);
        let words: Vec<&str> = drawn
            .iter()
            .filter_map(|part| match part {
                Part::Words(words) | Part::Link(words, _) => Some(words.as_str()),
                Part::Instant(_) => None,
            })
            .collect();
        sentence_reads_in_order(&view, &words);
        let mut instants = 0;
        view.elements(&mut |_, e| instants += usize::from(e.tag == Tag::Time));
        prop_assert_eq!(instants, drawn.iter().filter(|part| matches!(part, Part::Instant(_))).count());
    }

    #[test]
    fn a_sentence_of_one_part_draws_as_that_part(words in "[a-z ,.]{0,20}") {
        let (mut painter, _) = Painter::start(sentence::<()>(Telling::Read, [Sentence::from(words.as_str())]));
        prop_assert!(painter.paint(sentence::<()>(Telling::Read, words.as_str())).is_empty());
    }
}

/// An action of a line, and whether it is offered now, refused with why, or not offered.
fn offered() -> impl Strategy<Value = Option<Option<String>>> {
    prop_oneof![
        Just(None),
        Just(Some(None)),
        "[a-z]{1,8}".prop_map(|why| Some(Some(why)))
    ]
}

proptest! {
    #[test]
    fn the_line_has_a_button_for_each_action(
        actions in [offered(), offered(), offered(), offered(), offered(), offered()],
        above in 0..3_u8,
    ) {
        const DONE: Verb = Verb::new("Done", &[viewtree::Stroke::Char('d')]);
        let verbs = [Verb::UP, Verb::PREVIOUS, Verb::NEXT, Verb::TAKE_OUT, Verb::FILL, DONE];
        let names = ["Up", "Previous", "Next", "Take out", "Fill", "Done"];
        let (above, up) = match above {
            0 => (Above::Nothing, "Up"),
            1 => (Above::Home, "Home"),
            _ => (Above::Page("Errands"), "Up to Errands"),
        };
        let mut all = Offers::default();
        let mut wanted = Vec::new();
        for ((verb, name), action) in verbs.into_iter().zip(names).zip(actions) {
            let Some(why) = action else { continue };
            let can = why.clone().map_or_else(|| Can::now(()), Can::not);
            all = all.then(Offers::checked(vec![(verb, can)]));
            let name = if verb == Verb::UP { up } else { name };
            wanted.push((name.to_owned(), why));
        }
        let keys = Keyboard::default().over(all, |_| ());
        let here = Here { above, of: Some((1, 7)), name: "Book the ferry" };
        the_line_offers_what_the_page_does(&bottom_line(&keys, here), &wanted);
    }
}
