//! The four laws of the Still gate, over a keyed list whose readings are whole states or, once, a change (as an effect's
//! answer is): the person's presses add
//! one to a row, scrolling names the elements in view by their ids (any subset of the painted ids, so rows, texts and
//! ids that are no row at all), and readings arrive in any order.

use proptest::prelude::*;
use viewtree::node::{el, text};
use viewtree::program::{Hearing, Whose};
use viewtree::{Node, Program, Runtime, Tag};

#[derive(Clone, Debug)]
enum Msg {
    /// A source's value: the whole list.
    Reading(Vec<(u8, u8)>),
    /// An effect's answer: one more row, if its key is new.
    Append(u8),
    /// A press on a row.
    Bump(u8),
    /// A press that asks the box something, which the box answers with `Settled` naming the same number.
    Act(u8),
    /// The box's answer to `Act(cause)`: a whole state.
    Settled(Vec<(u8, u8)>, u8),
    /// A whole state the box folded for some device; the program cannot tell whose.
    Fold(Vec<(u8, u8)>),
}

struct List;

impl Program for List {
    type Model = Vec<(u8, u8)>;
    type Msg = Msg;
    type Effect = u8;
    type Flags = ();
    type Slot = ();
    type Sub = ();
    type Cause = u8;

    fn init((): ()) -> (Self::Model, Vec<u8>) {
        (vec![(0, 0), (1, 0), (2, 0)], Vec::new())
    }

    fn update(model: &mut Self::Model, msg: Msg) -> Vec<u8> {
        match msg {
            Msg::Reading(rows) | Msg::Settled(rows, _) | Msg::Fold(rows) => *model = rows,
            Msg::Act(cause) => return vec![cause],
            Msg::Append(key) => {
                if model.iter().all(|r| r.0 != key) {
                    model.push((key, 0));
                }
            }
            Msg::Bump(key) => model
                .iter_mut()
                .filter(|r| r.0 == key)
                .for_each(|r| r.1 += 1),
        }
        Vec::new()
    }

    fn owes(effect: &u8) -> Vec<u8> {
        vec![*effect]
    }

    fn settles(msg: &Msg) -> Vec<u8> {
        match msg {
            Msg::Settled(_, cause) => vec![*cause],
            // What an application wrote by hand: any fold lands the act.
            Msg::Fold(_) => vec![ACT],
            Msg::Reading(_) | Msg::Append(_) | Msg::Bump(_) | Msg::Act(_) => Vec::new(),
        }
    }

    fn view(model: &Self::Model) -> Node<Msg> {
        el(Tag::Div)
            .child(text("above"))
            .child(
                el(Tag::Ul)
                    .keyed(model.iter().map(|&(k, v)| {
                        let row = el(Tag::Li).click(Msg::Bump(k)).child(text(v.to_string()));
                        (format!("r{k}"), row.node())
                    }))
                    .node(),
            )
            .node()
    }
}

/// The act the person makes in the laws of the answer to an act.
const ACT: u8 = 7;

type Rows = Vec<(u8, u8)>;

fn rows() -> impl Strategy<Value = Rows> {
    proptest::collection::vec((0u8..6, 0u8..3), 0..6).prop_map(|mut rows| {
        let mut seen = std::collections::BTreeSet::new();
        rows.retain(|r| seen.insert(r.0));
        rows
    })
}

#[derive(Debug, Clone)]
enum Step {
    Reading(Rows),
    Bump(u8),
    Look(u64),
}

fn steps() -> impl Strategy<Value = Vec<Step>> {
    proptest::collection::vec(
        prop_oneof![
            rows().prop_map(Step::Reading),
            (0u8..6).prop_map(Step::Bump),
            any::<u64>().prop_map(Step::Look),
        ],
        0..12,
    )
}

fn ids(mask: u64) -> Vec<u32> {
    (1..=40).filter(|id| mask >> (id - 1) & 1 == 1).collect()
}

/// A runtime after `steps`, ending with the window named by `look`.
fn after(steps: &[Step]) -> Runtime<List> {
    let (mut rt, _) = Runtime::<List>::start(());
    for step in steps {
        match step {
            Step::Reading(rows) => drop(rt.reading(Msg::Reading(rows.clone()))),
            Step::Bump(key) => drop(rt.own(Msg::Bump(*key))),
            Step::Look(mask) => drop(rt.look(&ids(*mask))),
        }
    }
    rt
}

/// The rows from the first row in view to the last, as the list holds them.
fn in_view(rt: &Runtime<List>, model: &Rows) -> Rows {
    let keys: Vec<u8> = rt
        .window()
        .paths()
        .iter()
        .filter_map(|p| p[0].strip_prefix('r')?.parse().ok())
        .collect();
    let at = |k: Option<&u8>| k.and_then(|k| model.iter().position(|r| Some(&r.0) == Some(k)));
    match (
        at(keys.first()),
        at(keys.iter().max_by_key(|k| at(Some(k)))),
    ) {
        (Some(from), Some(to)) if from <= to => model[from..=to].to_vec(),
        _ => Vec::new(),
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(cases()))]

    /// Law 1: a reading that waits patches nothing and changes nothing; one that is taken leaves the rows in view as
    /// they were.
    #[test]
    fn a_reading_never_moves_the_window(before in steps(), reading in rows()) {
        let mut rt = after(&before);
        let (model, shown) = (rt.model().clone(), in_view(&rt, rt.model()));
        let frame = rt.reading(Msg::Reading(reading));
        if rt.waiting() > 0 {
            prop_assert!(frame.patches.is_empty() && frame.effects.is_empty());
            prop_assert_eq!(rt.model(), &model);
        } else {
            prop_assert_eq!(in_view(&rt, rt.model()), shown);
        }
    }

    /// Law 2: the same reading twice patches nothing the second time.
    #[test]
    fn a_reading_taken_twice_patches_nothing_the_second_time(before in steps(), reading in rows()) {
        let mut rt = after(&before);
        drop(rt.reading(Msg::Reading(reading.clone())));
        let again = rt.reading(Msg::Reading(reading));
        prop_assert!(again.patches.is_empty() && again.effects.is_empty());
    }

    /// Law 3: after the person shows what waits, the model is every reading folded in the order they came, and nothing
    /// waits.
    #[test]
    fn showing_catches_up(before in steps(), readings in proptest::collection::vec(
        prop_oneof![rows().prop_map(Msg::Reading), (0u8..6).prop_map(Msg::Append)], 1..5)) {
        let mut rt = after(&before);
        drop(rt.apply());
        let mut expected = rt.model().clone();
        for reading in &readings {
            List::update(&mut expected, reading.clone());
        }
        for reading in readings {
            drop(rt.reading(reading));
        }
        drop(rt.apply());
        prop_assert_eq!(rt.model(), &expected);
        prop_assert_eq!(rt.waiting(), 0);
    }

    /// Law 4: for readings that are whole states, the queue folds to the newest one, so a second reading does what it
    /// would have done alone.
    #[test]
    fn the_newest_whole_state_stands_for_the_queue(before in steps(), first in rows(), second in rows()) {
        let mut both = after(&before);
        let mut only = after(&before);
        drop(both.reading(Msg::Reading(first)));
        if both.waiting() == 0 {
            return Ok(());
        }
        drop(both.reading(Msg::Reading(second.clone())));
        drop(only.reading(Msg::Reading(second)));
        prop_assert_eq!(both.model(), only.model());
        prop_assert_eq!(both.waiting(), only.waiting());
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(cases()))]

    /// Law 5: a source's first message is the page's load and is taken at once, whatever it moves, behind the readings that
    /// wait: the model is those readings and then the load, in order, and nothing waits.
    #[test]
    fn a_sources_first_message_is_always_taken(before in steps(), waiting in rows(), load in rows()) {
        let mut rt = after(&before);
        drop(rt.reading(Msg::Reading(waiting)));
        drop(rt.hear(Msg::Reading(load.clone()), Hearing::Load));
        prop_assert_eq!(rt.model(), &load);
        prop_assert_eq!(rt.waiting(), 0);
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(cases()))]

    /// Law 6: what settles the cause of the person's own step is taken at once, whatever it moves, behind the readings
    /// that wait, and it is the person's; its cause is then spent.
    #[test]
    fn what_settles_an_own_step_is_always_taken(
        before in steps(), waiting in rows(), settled in rows(), cause in any::<u8>(),
    ) {
        let mut rt = after(&before);
        drop(rt.own(Msg::Act(cause)));
        drop(rt.reading(Msg::Reading(waiting)));
        let (_, whose) = rt.hear(Msg::Settled(settled.clone(), cause), Hearing::Reading);
        prop_assert_eq!(whose, Whose::Person);
        prop_assert_eq!(rt.model(), &settled);
        prop_assert_eq!(rt.waiting(), 0);
        let (_, again) = rt.hear(Msg::Settled(settled, cause), Hearing::Reading);
        prop_assert_eq!(again, Whose::Outside);
    }

    /// Law 7: a message that settles no cause the person's steps owe, and is no source's first, is a reading and
    /// does what the same state does as one.
    #[test]
    fn a_message_that_settles_nothing_owed_is_a_reading(
        before in steps(), settled in rows(), owed in any::<u8>(), other in any::<u8>(),
    ) {
        prop_assume!(owed != other);
        let mut heard = after(&before);
        let mut read = after(&before);
        drop(heard.own(Msg::Act(owed)));
        drop(read.own(Msg::Act(owed)));
        let (frame, whose) = heard.hear(Msg::Settled(settled.clone(), other), Hearing::Reading);
        let plain = read.reading(Msg::Reading(settled));
        prop_assert_eq!(whose, Whose::Outside);
        prop_assert_eq!(heard.model(), read.model());
        prop_assert_eq!(heard.waiting(), read.waiting());
        prop_assert_eq!(frame.patches, plain.patches);
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(cases()))]

    /// Law 3 of the plan: a fold that holds only another device's write is not the answer to this device's act, and
    /// its asks are not the person's.
    #[test]
    fn another_devices_fold_is_not_the_answer(before in steps(), theirs in rows()) {
        let mut rt = after(&before);
        drop(rt.own(Msg::Act(ACT)));
        let (_, whose) = rt.hear(Msg::Fold(theirs), Hearing::Reading);
        prop_assert_eq!(whose, Whose::Outside);
    }

    /// Law 6 of the plan: a reading that is what the person's press already did to the page is taken, with nothing
    /// to say that it is theirs.
    #[test]
    fn an_optimistic_reading_is_taken(before in steps(), key in 0u8..6) {
        let mut rt = after(&before);
        drop(rt.own(Msg::Bump(key)));
        let model = rt.model().clone();
        let frame = rt.reading(Msg::Reading(model));
        prop_assert!(frame.patches.is_empty());
        prop_assert_eq!(rt.waiting(), 0);
    }
}

/// 20,000 cases when `PROPTEST_CASES` says so, as the first run of a change does; else the default.
fn cases() -> u32 {
    std::env::var("PROPTEST_CASES")
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(256)
}
