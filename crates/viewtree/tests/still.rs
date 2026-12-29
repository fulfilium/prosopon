//! The laws of the Still gate, over a keyed list whose readings are whole states: the person's presses add
//! one to a row, scrolling names the elements in view by their ids (any subset of the painted ids, so rows, texts and
//! ids that are no row at all), and readings arrive in any order.

use proptest::prelude::*;
use std::collections::{BTreeMap, BTreeSet};
use viewtree::node::{el, text};
use viewtree::patch::Patch;
use viewtree::program::{Hearing, Source, Whose};
use viewtree::state::ObjectKey;
use viewtree::still::{Still, still};
use viewtree::{Attr, Covered, Node, Painter, Program, Runtime, Tag};

#[derive(Clone, Debug)]
enum Msg {
    /// A source's value: the whole list.
    Reading(Vec<(u8, u8)>),
    /// A press on a row.
    Bump(u8),
    /// A press that asks the box something.
    Act(u8),
    /// A whole state the box folded for some device; the program cannot tell whose.
    Fold(Vec<(u8, u8)>),
    /// The whole of what one held source reads.
    Of(u8, Vec<(u8, u8)>),
}

struct List;

impl Program for List {
    type Model = Vec<(u8, u8)>;
    type Msg = Msg;
    type Effect = u8;
    type Flags = ();
    type Slot = u8;
    type Sub = ();

    fn init((): ()) -> (Self::Model, Vec<u8>) {
        (vec![(0, 0), (1, 0), (2, 0)], Vec::new())
    }

    fn update(model: &mut Self::Model, msg: Msg) -> Vec<u8> {
        match msg {
            Msg::Reading(rows) | Msg::Fold(rows) | Msg::Of(_, rows) => *model = rows,
            Msg::Act(cause) => return vec![cause],
            Msg::Bump(key) => model
                .iter_mut()
                .filter(|r| r.0 == key)
                .for_each(|r| r.1 += 1),
        }
        Vec::new()
    }

    fn holds(msg: &Msg) -> Option<Source<u8>> {
        match msg {
            Msg::Of(source, _) => Some(Source::Slot(*source)),
            Msg::Reading(_) | Msg::Bump(_) | Msg::Act(_) | Msg::Fold(_) => None,
        }
    }

    fn view(model: &Self::Model) -> Node<Msg> {
        el(Tag::Div)
            .child(text("above"))
            .child(
                el(Tag::Ul)
                    .rows(model.iter().map(|&(k, v)| {
                        let row = el(Tag::Li).click(Msg::Bump(k)).child(text(v.to_string()));
                        (format!("r{k}"), row.node())
                    }))
                    .node(),
            )
            .node()
    }
}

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
    /// What the browser keeps in its place, and the ids in view, as bits.
    Look(Option<u32>, u64),
}

fn steps() -> impl Strategy<Value = Vec<Step>> {
    proptest::collection::vec(
        prop_oneof![
            rows().prop_map(Step::Reading),
            (0u8..6).prop_map(Step::Bump),
            (proptest::option::of(1u32..41), any::<u64>())
                .prop_map(|(anchor, mask)| Step::Look(anchor, mask)),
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
            Step::Reading(rows) => drop(
                rt.hear(
                    Msg::Reading(rows.clone()),
                    Hearing::Reading,
                    &Covered::default(),
                )
                .0,
            ),
            Step::Bump(key) => drop(rt.own(Msg::Bump(*key))),
            Step::Look(anchor, mask) => drop(rt.look(*anchor, &ids(*mask))),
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

    /// Law 1: a reading patches nothing or leaves the rows in view as they were.
    #[test]
    fn a_reading_never_moves_the_window(before in steps(), reading in rows()) {
        let mut rt = after(&before);
        let shown = in_view(&rt, rt.seen());
        let frame = rt.hear(Msg::Reading(reading), Hearing::Reading, &Covered::default()).0;
        prop_assert!(rt.waiting() == 0 || frame.patches.is_empty());
        prop_assert_eq!(in_view(&rt, rt.seen()), shown);
    }

    /// Law 2: the same reading twice patches nothing the second time.
    #[test]
    fn a_reading_taken_twice_patches_nothing_the_second_time(before in steps(), reading in rows()) {
        let mut rt = after(&before);
        drop(rt.hear(Msg::Reading(reading.clone()), Hearing::Reading, &Covered::default()).0);
        let again = rt.hear(Msg::Reading(reading), Hearing::Reading, &Covered::default()).0;
        prop_assert!(again.patches.is_empty() && again.effects.is_empty());
    }

    /// Law 3: a source's first message is the page's load and is shown at once, whatever it moves, and
    /// nothing of what it replaces waits after it.
    #[test]
    fn a_sources_first_message_is_always_taken(before in steps(), waiting in rows(), load in rows()) {
        let mut rt = after(&before);
        drop(rt.hear(Msg::Reading(waiting), Hearing::Reading, &Covered::default()).0);
        drop(rt.hear(Msg::Reading(load.clone()), Hearing::Load, &Covered::default()));
        prop_assert_eq!(rt.model(), &load);
        prop_assert_eq!(rt.waiting(), 0);
    }
}

/// An own step whose write is named `name`: pending until a message ends it.
fn wrote(rt: &mut Runtime<List>, msg: Msg, name: &str) -> ObjectKey {
    let name = ObjectKey(name.to_owned());
    drop(rt.own(msg));
    drop(rt.pend(name.clone(), []));
    name
}

fn named(of: &[ObjectKey], mask: u8) -> BTreeSet<ObjectKey> {
    of.iter()
        .enumerate()
        .filter(|(i, _)| mask >> i & 1 == 1)
        .map(|(_, name)| name.clone())
        .collect()
}

fn pending(rt: &Runtime<List>, source: Option<u8>) -> BTreeSet<ObjectKey> {
    let source = source.map(Source::Slot);
    rt.pending(source.as_ref()).cloned().collect()
}

#[derive(Debug, Clone)]
struct Heard {
    /// The held source that reads the whole list, or none for a change.
    source: Option<u8>,
    rows: Rows,
    includes: u8,
    ends: u8,
}

impl Heard {
    fn msg(&self) -> Msg {
        match self.source {
            Some(source) => Msg::Of(source, self.rows.clone()),
            None => Msg::Fold(self.rows.clone()),
        }
    }
}

fn one() -> impl Strategy<Value = Heard> {
    (proptest::option::of(0u8..2), rows(), 0u8..8, 0u8..8).prop_map(
        |(source, rows, includes, ends)| Heard {
            source,
            rows,
            includes,
            ends,
        },
    )
}

const SOURCES: [Option<u8>; 3] = [None, Some(0), Some(1)];

proptest! {
    #![proptest_config(ProptestConfig::with_cases(cases()))]

    /// Law 1 of the plan: a reading is the person's exactly if its state includes or ends a write of theirs pending for
    /// its source; and law 4: a write leaves a source's `pending` exactly when a message of that source ends it.
    #[test]
    fn a_reading_is_theirs_exactly_if_it_speaks_of_their_pending_write(
        before in steps(), messages in proptest::collection::vec(one(), 0..9),
    ) {
        let mut rt = after(&before);
        let own: Vec<ObjectKey> = (0..3)
            .map(|k| wrote(&mut rt, Msg::Bump(k), &format!("w{k}")))
            .collect();
        let mut left = SOURCES.map(|_| own.iter().cloned().collect::<BTreeSet<_>>());
        for m in messages {
            let covered = Covered { includes: named(&own, m.includes), ends: named(&own, m.ends) };
            let (_, whose) = rt.hear(m.msg(), Hearing::Reading, &covered);
            let of = SOURCES.iter().zip(&mut left).find(|(source, _)| **source == m.source);
            let (_, of) = of.expect("a source of the strategy");
            let speaks = !covered.includes.is_disjoint(of) || !covered.ends.is_disjoint(of);
            prop_assert_eq!(whose == Whose::Person, speaks);
            of.retain(|name| !covered.ends.contains(name));
            for (source, left) in SOURCES.iter().zip(&left) {
                prop_assert_eq!(&pending(&rt, *source), left);
            }
        }
    }

    /// A write's name and a reading of it commute: the person sees the same whether the page hears the name first or
    /// the state.
    #[test]
    fn a_writes_name_and_a_reading_of_it_commute(
        before in steps(), waiting in rows(), message in one(),
    ) {
        let name = ObjectKey("w".to_owned());
        let covered = Covered {
            includes: named(std::slice::from_ref(&name), message.includes),
            ends: named(std::slice::from_ref(&name), message.ends),
        };
        let start = || {
            let mut rt = after(&before);
            drop(rt.own(Msg::Bump(0)));
            drop(rt.hear(Msg::Fold(waiting.clone()), Hearing::Reading, &Covered::default()).0);
            rt
        };
        let mut early = start();
        drop(early.pend(name.clone(), []));
        drop(early.hear(message.msg(), Hearing::Reading, &covered));
        let mut late = start();
        drop(late.hear(message.msg(), Hearing::Reading, &Covered::default()));
        drop(late.pend(name, [(message.source.map(Source::Slot), covered)]));
        prop_assert_eq!(early.model(), late.model());
        prop_assert_eq!(early.seen(), late.seen());
        prop_assert_eq!(early.waiting(), late.waiting());
        for source in SOURCES {
            prop_assert_eq!(pending(&early, source), pending(&late, source));
        }
    }

    /// Law 2 of the plan: the first reading that includes the person's write is shown in its frame, with the
    /// readings that waited; nothing waits after it.
    #[test]
    fn the_reading_that_includes_their_write_does_not_wait(
        before in steps(), waiting in rows(), landed in rows(), key in 0u8..6,
    ) {
        let mut rt = after(&before);
        let name = wrote(&mut rt, Msg::Bump(key), "w");
        drop(rt.hear(Msg::Reading(waiting), Hearing::Reading, &Covered::default()).0);
        let covered = Covered { includes: BTreeSet::from([name.clone()]), ends: BTreeSet::from([name.clone()]) };
        let (_, whose) = rt.hear(Msg::Fold(landed.clone()), Hearing::Reading, &covered);
        prop_assert_eq!(whose, Whose::Person);
        prop_assert_eq!(rt.model(), &landed);
        prop_assert_eq!(rt.waiting(), 0);
    }

    /// Law 3 of the plan: a fold that includes only another device's write is not the answer to this device's step,
    /// and the write stays pending; the join that includes both is the answer, and `ends` ends it.
    #[test]
    fn another_devices_fold_is_not_the_answer(before in steps(), theirs in rows(), joined in rows()) {
        let mut rt = after(&before);
        let name = wrote(&mut rt, Msg::Act(7), "w");
        let (_, whose) = rt.hear(Msg::Fold(theirs), Hearing::Reading, &Covered::default());
        prop_assert_eq!(whose, Whose::Outside);
        prop_assert_eq!(pending(&rt, None), BTreeSet::from([name.clone()]));
        let covered = Covered { includes: BTreeSet::from([name.clone()]), ends: BTreeSet::from([name.clone()]) };
        let (_, whose) = rt.hear(Msg::Fold(joined), Hearing::Reading, &covered);
        prop_assert_eq!(whose, Whose::Person);
        prop_assert!(pending(&rt, None).is_empty());
    }

    /// Law 6 of the plan: a reading that is what the person's press already did to the page is shown, with
    /// nothing to say that it is theirs.
    #[test]
    fn an_optimistic_reading_is_taken(before in steps(), key in 0u8..6) {
        let mut rt = after(&before);
        drop(rt.apply());
        drop(rt.own(Msg::Bump(key)));
        let model = rt.model().clone();
        let frame = rt.hear(Msg::Reading(model), Hearing::Reading, &Covered::default()).0;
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

/// Two lists, each under a heading: the rows of each, by key and height.
type Lists = [Rows; 2];

fn page(lists: &Lists) -> Node<Msg> {
    let list = |name: &str, rows: &Rows| {
        let rows = rows.iter().map(|&(key, height)| {
            let row = el(Tag::Li).child(text(height.to_string()));
            (format!("{name}{key}"), row.node())
        });
        [
            el(Tag::H2).child(text(name)).node(),
            el(Tag::Ul).rows(rows).node(),
        ]
    };
    let [first, second] = lists;
    let parts = list("a", first).into_iter().chain(list("b", second));
    parts.fold(el(Tag::Div), viewtree::node::El::child).node()
}

/// The headings and the rows of the page from the top down, each with the place of its top; a heading has no key.
fn tops(lists: &Lists) -> Vec<((usize, Option<u8>), u32)> {
    let blocks = lists.iter().enumerate().flat_map(|(list, rows)| {
        let rows = rows
            .iter()
            .map(move |&(key, height)| ((list, Some(key)), u32::from(height) + 1));
        std::iter::once(((list, None), 1)).chain(rows)
    });
    blocks
        .scan(0, |top, (block, height)| {
            *top += height;
            Some((block, *top - height))
        })
        .collect()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(cases()))]

    /// The page beside a browser: it keeps the first heading or row in view in its place, or the start of the page where
    /// that is in view. No row in view moves by what the page takes in, and what changes only over that first thing
    /// or under the rows is always taken.
    #[test]
    fn no_row_in_view_moves_where_the_browser_keeps_the_first_thing_in_view(
        shown in [rows(), rows()], news in [rows(), rows()], more in rows(), from in 0usize..14, count in 1usize..8, scrolled in any::<bool>(),
    ) {
        let (painter, patches) = Painter::start(page(&shown));
        let ids = patches.iter().filter_map(|patch| match patch {
            Patch::Element { id, tag, .. } if *tag == Tag::H2 || *tag == Tag::Li => Some(*id),
            _ => None,
        });
        let blocks: Vec<_> = tops(&shown).into_iter().zip(ids).collect();
        prop_assert_eq!(blocks.len(), 2 + shown[0].len() + shown[1].len());
        let from = if scrolled { from % blocks.len() } else { 0 };
        let view = &blocks[from..blocks.len().min(from + count)];
        let ids: Vec<u32> = view.iter().map(|(_, id)| *id).collect();
        let anchor = scrolled.then(|| ids[0]);
        let window = painter.window(anchor, &ids);

        if still(&page(&shown), &page(&news), &window) == Still::Taken {
            let now: BTreeMap<_, _> = tops(&news).into_iter().collect();
            let (first, top) = view[0].0;
            let moved = if scrolled { i64::from(now[&first]) - i64::from(top) } else { 0 };
            for ((block, top), _) in view.iter().filter(|((block, _), _)| block.1.is_some()) {
                prop_assert_eq!(i64::from(now[block]) - i64::from(*top), moved);
            }
        }

        let mut after = shown.clone();
        after[1].extend(more.iter().map(|&(key, height)| (key + 10, height)));
        // The first list is over the second heading, and out of view where that comes first in view.
        if scrolled && blocks[from].0.0.0 == 1 {
            after[0].clone_from(&news[0]);
        }
        prop_assert_eq!(still(&page(&shown), &page(&after), &window), Still::Taken);
    }
}

/// A list whose row `nth` is still being written, or none.
fn talk(rows: &[u8], nth: Option<usize>) -> Node<Msg> {
    let rows = rows.iter().enumerate().map(|(at, height)| {
        let said = el(Tag::Div).child(text(height.to_string()));
        let said = match nth {
            Some(nth) if nth == at => said.set(Attr::Unfinished, "true"),
            Some(_) | None => said,
        };
        (at.to_string(), el(Tag::Li).child(said.node()).node())
    });
    el(Tag::Ul).rows(rows).node()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(cases()))]

    /// A reading that adds to a row that is still being written, or ends it, waits exactly when rows under it are in view.
    #[test]
    fn a_row_being_written_waits_only_for_the_rows_in_view_under_it(
        shown in proptest::collection::vec(0u8..3, 1..8), nth in 0usize..8, more in 1u8..3, whole in any::<bool>(),
        from in 0usize..8, count in 1usize..8,
    ) {
        let (nth, from) = (nth % shown.len(), from % shown.len());
        let was = talk(&shown, Some(nth));
        let (painter, patches) = Painter::start(was.clone());
        let ids: Vec<u32> = patches.iter().filter_map(|patch| match patch {
            Patch::Element { id, tag: Tag::Li, .. } => Some(*id),
            _ => None,
        }).collect();
        let last = shown.len().min(from + count) - 1;
        let window = painter.window((from > 0).then(|| ids[from]), &ids[from..=last]);
        let mut grown = shown;
        grown[nth] += more;
        let now = talk(&grown, (!whole).then_some(nth));
        let waits = (from..last).contains(&nth);
        prop_assert_eq!(still(&was, &now, &window) == Still::Taken, !waits);
    }
}
