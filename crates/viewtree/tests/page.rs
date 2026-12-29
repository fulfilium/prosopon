//! Laws G, O and H of `docs/one-circuit.md`, against the page runtime with a store kept as data. The page has two
//! shared parts on one store: the marks, which the tab folds, and the tally, which the server computes.
//!
//! G. Each shared part has one entry for each of the person's own writes that is not settled, with its standing: what
//!    the store has said of it. When the store holds a later own write of the row of a refused one, the refused one
//!    has no entry: the person tried again, and it was taken. A view part has no entry.
//! O. A part the server computes ends at the newest answer, whatever order the answers arrive in.
//! H. What the page reads right after an act is the act's events applied to what it read before, for a part of
//!    either kind. For the tally, `viewtree::laws::lens` checks `apply(e, f(S)) = f(S with e)`: once the store takes
//!    the writes, its answer is what the page already read.
//!
//! Beside them, the runtime's `Store` source is what it sends while the store is reachable: the writes neither taken
//! nor refused, and the tally while none has come or an answer without it has come since, at more writes.
//! While the store is out of reach it is a wait. A tick or a view part's event never moves it.

mod toy;

use std::collections::{BTreeMap, BTreeSet};
use std::convert::Infallible;

use proptest::prelude::*;
use viewtree::gap::{Mark, OFFLINE_UNKEPT, STILL_TRYING_AFTER, UNREAD, Unkept};
use viewtree::laws::lens;
use viewtree::live::{self, Heard, Source, Spoken, Syncing, Undo};
use viewtree::node::{el, text};
use viewtree::page::{Msg, Page, Paged, Slot, Writes};
use viewtree::program::{Covered, Hearing, Program, Whose};
use viewtree::replica::{Computes, Holds, Needs, Network, Over, Store as _};
use viewtree::state::{Kept, Known, ObjectKey, Said, Set, Standing, Update, Written};
use viewtree::{Node, Parts, Runtime, SubPatch, Tag};

use toy::{Answer, Entry, Held, LOG, Marks, RECORD, REFUSED_FROM, Record, TALLY, Tally, record};

#[derive(Parts)]
#[store(Held)]
#[expect(
    dead_code,
    reason = "a struct of parts names them; it is never a value"
)]
struct Board {
    #[place(shared = "toy")]
    marks: Marks,
    #[place(shared = "toy")]
    tally: Tally,
    #[place(view)]
    now: Set<u64>,
    #[place(view)]
    draft: Set<String>,
}

#[derive(Debug, Clone)]
enum Act {
    Mark(u8),
    /// Marks rows and offers to undo it. A mark cannot be taken off, so the inverse is a second mark on the row.
    Undoably(Vec<u8>),
    Tick(u64),
    Type(String),
}

impl Page for Board {
    type State = Board;
    type Act = Act;
    type Effect = ();
    type Flags = ();

    fn init((): ()) -> (Vec<Act>, Vec<()>) {
        (Vec::new(), Vec::new())
    }

    fn act(_: &Known<Board>, act: Act) -> (Update<Board>, Vec<()>) {
        let update = match act {
            Act::Mark(row) => Board::marks(row),
            Act::Undoably(rows) => {
                let words = format!("{} marked.", rows.len());
                Update::undoable::<BoardMarks>(words, rows.into_iter().map(|row| (row, row)))
            }
            Act::Tick(now) => Board::now(now),
            Act::Type(words) => Board::draft(words),
        };
        (update, Vec::new())
    }

    fn view(known: &Known<Board>) -> Node<Act> {
        let row = text(format!("{:?} {}", known.marks.value, known.tally.value));
        el(Tag::Ul).rows([("board".to_owned(), row)]).node()
    }
}

impl Writes for Board {
    fn replica((): &()) -> BoardReplica {
        BoardReplica {
            store: Held::default(),
            marks: Computes::tab(),
            tally: Computes::server(TALLY),
        }
    }

    fn now(known: &Known<Board>) -> u64 {
        known.now.value
    }
}

/// What the person and the world do.
#[derive(Debug, Clone)]
enum Step {
    Act(Act),
    /// The store takes the first `n` writes of the send now going, and answers it.
    Answer(usize),
    /// An answer sent before arrives again, late.
    Late(usize),
    /// The store sends the tally as it was over the first `n` writes of its chain.
    Value(usize),
    Unreached,
    /// The store could not read what was sent.
    Refused,
    Online,
}

fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        3 => prop_oneof![0u8..8, REFUSED_FROM..REFUSED_FROM + 2].prop_map(|row| Step::Act(Act::Mark(row))),
        1 => (0u64..1_000).prop_map(|now| Step::Act(Act::Tick(now))),
        1 => "[a-c]{0,3}".prop_map(|w| Step::Act(Act::Type(w))),
        2 => (0usize..4).prop_map(Step::Answer),
        1 => (0usize..8).prop_map(Step::Late),
        1 => (0usize..8).prop_map(Step::Value),
        1 => Just(Step::Unreached),
        1 => Just(Step::Refused),
        1 => Just(Step::Online),
    ]
}

/// The laws' own account of what the tab has heard.
#[derive(Default)]
struct Account {
    writes: Vec<(ObjectKey, u8, u64)>,
    /// The longest chain heard.
    log: Vec<Entry>,
    refused: BTreeMap<String, String>,
    /// The longest chain since a tally came: that tally goes on over the rows that come after it.
    newest: Option<Vec<String>>,
    record: Line,
}

/// Where the record is, as the tab heard it.
#[derive(Default, PartialEq)]
enum Line {
    #[default]
    Here,
    Away,
    /// It was away, and is asked again.
    Trying,
    Refused(Vec<Entry>),
}

impl Account {
    fn heard(&mut self, answer: &Answer) {
        if answer.log.len() > self.log.len() {
            self.log.clone_from(&answer.log);
        }
        self.refused.extend(answer.refused.clone());
        let kept = self.newest.as_ref().map_or(0, Vec::len);
        let first = self.newest.is_none() && answer.values.contains_key(TALLY);
        if first || (self.newest.is_some() && answer.log.len() >= kept) {
            self.newest = Some(names(&answer.log));
        }
        // An answer that leaves nothing to say took the letter, and any answer shows that the record is there.
        if self.letter().is_empty() || matches!(self.record, Line::Away | Line::Trying) {
            self.record = Line::Here;
        }
        self.settle();
    }

    /// The record refused one letter, and not the next.
    fn settle(&mut self) {
        if matches!(&self.record, Line::Refused(letter) if *letter != self.letter()) {
            self.record = Line::Here;
        }
    }

    fn letter(&self) -> Vec<Entry> {
        let open = self.held().filter(|(key, ..)| !self.taken(key));
        let entry = |(key, row, _): &(ObjectKey, u8, u64)| Entry {
            key: key.0.clone(),
            row: *row,
        };
        open.map(entry).collect()
    }

    fn taken(&self, key: &ObjectKey) -> bool {
        self.log.iter().any(|entry| entry.key == key.0)
    }

    fn held(&self) -> impl Iterator<Item = &(ObjectKey, u8, u64)> {
        self.writes
            .iter()
            .filter(|(key, ..)| !self.refused.contains_key(&key.0))
    }

    fn said(&self, key: &ObjectKey) -> Said {
        match self.refused.get(&key.0) {
            Some(words) => Said::Refused {
                words: words.clone(),
            },
            None if self.taken(key) => Said::Has,
            None => Said::NotYet,
        }
    }

    fn own<K: Ord>(&self, row: impl Fn(u8) -> K) -> BTreeMap<K, Vec<(ObjectKey, Written)>> {
        let mut own: BTreeMap<K, Vec<_>> = BTreeMap::new();
        for (key, written, at) in &self.writes {
            let standing = toy::standing(self.said(key));
            let wait = None;
            let write = (
                key.clone(),
                Written {
                    at: *at,
                    standing,
                    wait,
                },
            );
            own.entry(row(*written)).or_default().push(write);
        }
        own
    }

    /// The mark of the writes about a row: the latest that the record has not taken speaks, except a refused one after
    /// which a write was taken.
    fn mark(&self, about: impl Fn(u8) -> bool) -> Mark<'_> {
        let own = self.writes.iter().filter(|(_, row, _)| about(*row));
        let own: Vec<_> = own.collect();
        let speaks = own.iter().enumerate().rev().find(|(i, (key, ..))| {
            let retaken = own[*i..].iter().any(|(later, ..)| self.taken(later));
            !self.taken(key) && (!self.refused.contains_key(&key.0) || !retaken)
        });
        let Some((_, (key, _, at))) = speaks else {
            return Mark::Quiet;
        };
        match self.refused.get(&key.0) {
            Some(words) => Mark::Refused { words },
            None => match self.record {
                Line::Here | Line::Refused(_) if NOW > at + STILL_TRYING_AFTER => Mark::StillTrying,
                Line::Here | Line::Refused(_) | Line::Away | Line::Trying => Mark::Quiet,
            },
        }
    }

    fn marks(&self) -> BTreeSet<u8> {
        let held = self.log.iter().map(|entry| entry.row);
        held.chain(self.held().map(|(_, row, _)| *row)).collect()
    }

    fn tally(&self) -> (u64, Option<Vec<String>>) {
        let under = self.newest.clone().unwrap_or_default();
        let open = self.held().filter(|(key, ..)| !under.contains(&key.0));
        (
            under.len() as u64 + open.count() as u64,
            self.newest.clone(),
        )
    }

    fn syncing(&self) -> Syncing<Vec<Entry>> {
        let asks = self.newest.is_none();
        let letter = self.letter();
        match self.record {
            Line::Here | Line::Trying => Syncing::Send {
                letter,
                needs: Needs {
                    readings: asks.then(|| TALLY.to_owned()).into_iter().collect(),
                    holds: Holds::Everything,
                },
            },
            Line::Refused(_) => Syncing::Listen { letter },
            Line::Away => Syncing::Wait,
        }
    }
}

/// Between the first and the last write of a run, a write has waited for as long as a row stays silent.
const NOW: u64 = STILL_TRYING_AFTER + 500;

type Running = Runtime<Paged<Board>>;

fn known(runtime: &Running) -> Known<Board> {
    runtime
        .model()
        .known()
        .expect("the toy store never fails")
        .clone()
}

fn syncing(runtime: &Running) -> Option<Syncing<Vec<Entry>>> {
    match runtime
        .active()
        .get(&Slot::<Infallible>::Live(live::Slot::Store(record())))?
    {
        Source::Store(telling) => Some(telling.syncing.clone()),
        Source::Undo(_) | Source::Waits(_) => None,
    }
}

/// The names of the writes the person is offered to undo, and the words.
fn offered(runtime: &Running) -> Option<(Vec<ObjectKey>, Undo)> {
    runtime
        .active()
        .iter()
        .find_map(|(slot, source)| match (slot, source) {
            (Slot::Live(live::Slot::Undo(keys)), Source::Undo(undo)) => {
                Some((keys.clone(), undo.clone()))
            }
            (Slot::Live(_) | Slot::Asked(_), _) => None,
        })
}

fn stored(heard: Heard<Answer, String>) -> Msg<Board> {
    Msg::Store(Spoken::Other(RECORD.to_owned(), heard))
}

fn names(log: &[Entry]) -> Vec<String> {
    log.iter().map(|entry| entry.key.clone()).collect()
}

fn heads(keys: Vec<String>) -> BTreeMap<String, Vec<String>> {
    BTreeMap::from([(LOG.to_owned(), keys)])
}

proptest! {
    #[test]
    fn laws_g_and_h(steps in prop::collection::vec(step(), 0..40)) {
        let (mut runtime, _) = Running::start(());
        let mut record = Record::default();
        let mut sent: Vec<Answer> = Vec::new();
        let mut account = Account::default();
        for step in steps {
            let before = known(&runtime);
            let msg = match &step {
                Step::Act(act) => Msg::Act(act.clone()),
                Step::Answer(n) => {
                    let Some(Syncing::Send { letter, needs }) = syncing(&runtime) else { continue };
                    record.take(&letter[..(*n).min(letter.len())]);
                    let answer = record.answer(&needs.readings);
                    sent.push(answer.clone());
                    account.heard(&answer);
                    stored(Heard::Took(answer))
                }
                Step::Late(i) => {
                    let Some(answer) = sent.get(*i).cloned() else { continue };
                    account.heard(&answer);
                    stored(Heard::Took(answer))
                }
                Step::Value(n) => {
                    let answer = record.answer_at(*n, &[TALLY.to_owned()]);
                    account.heard(&answer);
                    stored(Heard::Took(answer))
                }
                Step::Unreached => {
                    account.record = Line::Away;
                    stored(Heard::Unreached)
                }
                Step::Refused => {
                    account.record = Line::Refused(account.letter());
                    stored(Heard::Refused("unreadable".to_owned()))
                }
                Step::Online => {
                    account.record = match account.record {
                        Line::Away | Line::Trying => Line::Trying,
                        Line::Here | Line::Refused(_) => Line::Here,
                    };
                    stored(Heard::Online)
                }
            };
            let frame = runtime.send(msg);
            let after = known(&runtime);

            // H, for a part of either kind.
            match &step {
                Step::Act(Act::Mark(row)) => {
                    let key = ObjectKey(format!("w{:04}", account.writes.len()));
                    account.writes.push((key, *row, before.now.value));
                    account.settle();
                    let mut marks = before.marks.value.clone();
                    marks.insert(*row);
                    prop_assert_eq!(&after.marks.value, &marks);
                    prop_assert_eq!(after.tally.value, before.tally.value + 1);
                }
                Step::Act(Act::Undoably(_)) => unreachable!("no step makes one here"),
                Step::Act(Act::Tick(now)) => prop_assert_eq!(after.now.value, *now),
                Step::Act(Act::Type(words)) => prop_assert_eq!(&after.draft.value, words),
                Step::Answer(_) | Step::Late(_) | Step::Value(_) | Step::Unreached | Step::Refused | Step::Online => {
                    prop_assert_eq!(after.now.value, before.now.value);
                    prop_assert_eq!(&after.draft.value, &before.draft.value);
                }
            }
            prop_assert_eq!(&after.marks.value, &account.marks());
            let (tally, at) = account.tally();
            prop_assert_eq!(after.tally.value, tally);
            prop_assert_eq!(&after.tally.at, &at.map(heads));

            // G, over both kinds.
            prop_assert_eq!(&after.marks.own, &account.own(|row| row));
            prop_assert_eq!(&after.tally.own, &account.own(|_| ()));
            for (_, row, _) in &account.writes {
                prop_assert_eq!(after.marks.mark(row, NOW), account.mark(|other| other == *row));
            }
            prop_assert_eq!(after.tally.mark(&(), NOW), account.mark(|_| true));
            prop_assert!(after.now.own.is_empty() && after.draft.own.is_empty());
            prop_assert!(after.now.at.is_none() && after.draft.at.is_none());

            // The source.
            prop_assert_eq!(syncing(&runtime), Some(account.syncing()));
            if matches!(step, Step::Act(Act::Tick(_) | Act::Type(_))) {
                let moved = frame.subs.iter().any(|p| {
                    matches!(p, SubPatch::Start { slot: Slot::Live(live::Slot::Store(_)), .. } | SubPatch::Stop { slot: Slot::Live(live::Slot::Store(_)) })
                });
                prop_assert!(!moved);
            }
        }
    }
}

proptest! {
    /// O: the store of record answers the tally at several points of one chain; in any order of arrival the page ends
    /// at the answer at the longest of them.
    #[test]
    fn law_o(
        (rows, order) in prop::collection::vec(0u8..8, 1..8).prop_flat_map(|rows| {
            let cuts: Vec<usize> = (0..=rows.len()).collect();
            (Just(rows), Just(cuts).prop_shuffle())
        })
    ) {
        let mut record = Record::default();
        let entries: Vec<Entry> = rows
            .iter()
            .enumerate()
            .map(|(i, row)| Entry { key: format!("o{i:04}"), row: *row })
            .collect();
        record.take(&entries);
        let (mut runtime, _) = Running::start(());
        for &cut in &order {
            let answer = record.answer_at(cut, &[TALLY.to_owned()]);
            runtime.send(stored(Heard::Took(answer)));
        }
        let tally = known(&runtime).tally;
        prop_assert_eq!(tally.value, rows.len() as u64);
        prop_assert_eq!(tally.at, Some(heads(names(&record.log))));
    }

    /// H for the tally, by `lens`: the store holds a chain from others, the person's own marks, and the store's
    /// answer to some of them, refusals among them.
    #[test]
    fn law_h_for_the_tally(
        theirs in prop::collection::vec(0u8..8, 0..4),
        own in prop::collection::vec(any::<u8>(), 0..4),
        taken in 0usize..4,
        mark in any::<u8>(),
    ) {
        let mut record = Record::default();
        let entries: Vec<Entry> = theirs
            .iter()
            .enumerate()
            .map(|(i, row)| Entry { key: format!("o{i:04}"), row: *row })
            .collect();
        record.take(&entries);
        let mut held = Held::default();
        for (at, row) in own.iter().enumerate() {
            held.seal(row, at as u64, Over::Screen(&held.heads().expect("heads"))).expect("a toy write seals");
        }
        let sent = held.letters().expect("a toy letter").remove(&toy::record()).expect("a letter to the record");
        record.take(&sent[..taken.min(sent.len())]);
        held.join(&toy::record(), &record.answer(&[])).expect("a toy answer joins");
        prop_assert_eq!(lens::<_, Tally>(&held, toy::tally, &mark), Ok(()));
    }
}

/// What happens around an undoable write.
#[derive(Debug, Clone)]
enum Around {
    Mark(u8),
    Undoably(Vec<u8>),
    Undo,
    Answer,
    Unreached,
}

fn around() -> impl Strategy<Value = Around> {
    let row = || prop_oneof![4 => 0u8..4, 1 => Just(REFUSED_FROM)];
    prop_oneof![
        1 => row().prop_map(Around::Mark),
        2 => prop::collection::vec(row(), 0..3).prop_map(Around::Undoably),
        1 => Just(Around::Undo),
        1 => Just(Around::Answer),
        1 => Just(Around::Unreached),
    ]
}

proptest! {
    /// The notice is a function of the page's writes: the newest undoable group, while the store has refused none of it
    /// and no later write is about one of its rows. A press writes the inverses, last first, and only when it stands.
    #[test]
    fn the_notice_is_the_newest_undoable_writes_while_they_stand(
        steps in prop::collection::vec(around(), 0..24)
    ) {
        let (mut runtime, _) = Running::start(());
        let mut record = Record::default();
        let mut rows: Vec<u8> = Vec::new();
        let mut refused: BTreeSet<usize> = BTreeSet::new();
        let mut newest = 0..0;
        for step in steps {
            let stood = offered(&runtime);
            let msg = match step {
                Around::Mark(row) => {
                    rows.push(row);
                    Msg::Act(Act::Mark(row))
                }
                Around::Undoably(group) => {
                    if !group.is_empty() {
                        newest = rows.len()..rows.len() + group.len();
                        rows.extend(&group);
                    }
                    Msg::Act(Act::Undoably(group))
                }
                Around::Undo => {
                    if stood.is_some() {
                        let inverses: Vec<u8> = rows[newest.clone()].iter().rev().copied().collect();
                        rows.extend(inverses);
                    }
                    Msg::Undo
                }
                Around::Answer => {
                    let Some(Syncing::Send { letter, needs }) = syncing(&runtime) else {
                        runtime.send(stored(Heard::Online));
                        continue;
                    };
                    record.take(&letter);
                    refused = (0..rows.len()).filter(|i| rows[*i] >= REFUSED_FROM).collect();
                    stored(Heard::Took(record.answer(&needs.readings)))
                }
                Around::Unreached => stored(Heard::Unreached),
            };
            runtime.send(msg);

            let stands = !newest.is_empty()
                && newest.clone().all(|i| !refused.contains(&i))
                && rows[newest.end..].iter().all(|row| !rows[newest.clone()].contains(row));
            let expected = stands.then(|| (
                newest.clone().map(|i| ObjectKey(format!("w{i:04}"))).collect::<Vec<_>>(),
                Undo { words: format!("{} marked.", newest.len()) },
            ));
            prop_assert_eq!(offered(&runtime), expected);
            let marks: BTreeSet<u8> = rows
                .iter()
                .enumerate()
                .filter(|(i, _)| !refused.contains(i))
                .map(|(_, row)| *row)
                .collect();
            prop_assert_eq!(known(&runtime).marks.value, marks);
        }
    }
}

fn drawn(runtime: &Running) -> String {
    Paged::<Board>::view(runtime.model()).words()
}

/// The root says to keep the page open while a write waits for the connection, also while the store is asked again, and
/// says nothing before it and after it.
#[test]
fn the_root_draws_the_offline_line_while_a_write_waits() {
    let (mut runtime, _) = Running::start(());
    assert!(
        !drawn(&runtime).contains(OFFLINE_UNKEPT),
        "no write: no line"
    );
    runtime.send(stored(Heard::Unreached));
    runtime.send(Msg::Act(Act::Mark(1)));
    assert!(
        drawn(&runtime).contains(OFFLINE_UNKEPT),
        "no device keeps it"
    );
    runtime.send(stored(Heard::Online));
    assert!(
        drawn(&runtime).contains(OFFLINE_UNKEPT),
        "a try is not an answer"
    );
    let empty = Record::default().answer(&[]);
    runtime.send(stored(Heard::Took(empty)));
    assert!(
        !drawn(&runtime).contains(OFFLINE_UNKEPT),
        "it answered: going, no line"
    );
}

/// A server that refuses what is sent is not out of reach. The foot says its words while a write waits, also while the
/// server is asked again.
#[test]
fn a_server_that_refuses_is_not_the_connection() {
    let words = "The office is closed today.";
    let (mut runtime, _) = Running::start(());
    runtime.send(stored(Heard::Refused(words.to_owned())));
    assert!(!drawn(&runtime).contains(words), "no write waits");
    runtime.send(Msg::Act(Act::Mark(1)));
    for msg in [
        stored(Heard::Refused(words.to_owned())),
        stored(Heard::Online),
        Msg::Act(Act::Mark(2)),
    ] {
        runtime.send(msg);
        assert!(drawn(&runtime).contains(words));
        assert_eq!(known(&runtime).marks.network, Network::Online);
    }
    let Some(Syncing::Send { letter, needs }) = syncing(&runtime) else {
        panic!("the server is asked again");
    };
    let mut record = Record::default();
    record.take(&letter);
    runtime.send(stored(Heard::Took(record.answer(&needs.readings))));
    assert!(!drawn(&runtime).contains(words));
}

/// A device with no room is not the connection: the page still reaches the others. The foot says why the device keeps
/// nothing while the write could be lost, and no longer than that.
#[test]
fn a_device_that_keeps_nothing_is_not_the_connection() {
    let (mut runtime, _) = Running::start(());
    runtime.send(Msg::Act(Act::Mark(1)));
    let full = Unkept::NoRoom.words();
    let refused = Heard::Refused(Unkept::NoRoom);
    runtime.send(Msg::Store(Spoken::Device(refused)));
    assert_eq!(known(&runtime).marks.network, Network::Online);
    assert!(
        drawn(&runtime).contains(full),
        "only the page has the write"
    );
    for msg in [
        Msg::Store(Spoken::Device(Heard::Online)),
        Msg::Store(Spoken::Device(Heard::Refused(Unkept::NoRoom))),
        Msg::Act(Act::Mark(2)),
    ] {
        runtime.send(msg);
        assert!(drawn(&runtime).contains(full), "it is asked again");
    }
    let Some(Syncing::Send { letter, needs }) = syncing(&runtime) else {
        panic!("the others are still told");
    };
    let mut record = Record::default();
    record.take(&letter);
    runtime.send(stored(Heard::Took(record.answer(&needs.readings))));
    assert!(!drawn(&runtime).contains(full), "the record has the writes");
}

/// What this device kept does not read. The foot says that, and not that the connection is lost. A write made after it is
/// not called kept while the device has not taken it, and the line stands until the device answers with what reads.
#[test]
fn a_device_whose_things_do_not_read_is_told_as_that() {
    let device = |heard| Msg::Store(Spoken::Device(heard));
    let (mut runtime, _) = Running::start(());
    runtime.send(device(Heard::Garbled));
    assert!(drawn(&runtime).contains(UNREAD));
    assert_eq!(known(&runtime).marks.network, Network::Online);

    runtime.send(Msg::Act(Act::Mark(1)));
    assert!(drawn(&runtime).contains(UNREAD));
    let own = &known(&runtime).marks.own;
    let writes: Vec<&Written> = own.values().flatten().map(|(_, write)| write).collect();
    assert_eq!(writes.len(), 1);
    assert!(!writes[0].standing.kept());
    runtime.send(device(Heard::Online));
    assert!(drawn(&runtime).contains(UNREAD), "it is asked again");

    let empty = Record::default().answer(&[]);
    runtime.send(device(Heard::Took(empty)));
    assert!(!drawn(&runtime).contains(UNREAD));
}

/// Another device's write that would change a row in view waits. This page draws all marks in one row. The store's
/// answer that takes the person's write leaves that row as the model already read, so the other write waits on. The one
/// that refuses it rewrites the row, which is then told as the model has it.
#[test]
fn an_answer_to_the_persons_write_tells_the_row_it_rewrites() {
    let theirs = Entry {
        key: "x0000".to_owned(),
        row: 3,
    };
    for (own, waiting) in [(1, 1), (REFUSED_FROM, 0)] {
        let (mut runtime, _) = Running::start(());
        runtime.look(None, &(1..=40).collect::<Vec<u32>>());
        runtime.send(Msg::Act(Act::Mark(own)));
        let Some(Syncing::Send { letter, .. }) = syncing(&runtime) else {
            panic!("the write is on its way");
        };
        let mut record = Record::default();
        for (sent, heard) in [
            (vec![theirs.clone()], (Whose::Outside, 1)),
            (letter, (Whose::Person, waiting)),
        ] {
            record.take(&sent);
            let answer = stored(Heard::Took(record.answer(&[])));
            let (_, whose) = runtime.hear(answer, Hearing::Reading, &Covered::default());
            assert_eq!((whose, runtime.waiting()), heard, "a mark on row {own}");
        }
        assert!(
            known(&runtime).marks.value.contains(&3),
            "the model took it"
        );
    }
}

/// A row says "still trying" while a write could be lost: no holder has it. With two people and no server, a message
/// that the device keeps can wait for days for the other person's program.
#[test]
fn a_write_that_one_holder_has_is_not_still_trying() {
    let mark = |device: Kept, other: Said| {
        let others = BTreeMap::from([("ada".to_owned(), other)]);
        let write = Written {
            at: 0,
            standing: Standing { device, others },
            wait: None,
        };
        Mark::of(Some(&write), Network::Online, STILL_TRYING_AFTER + 1) == Mark::StillTrying
    };
    assert!(mark(Kept::NotYet, Said::NotYet));
    assert!(!mark(Kept::Has, Said::NotYet));
    assert!(!mark(Kept::NotYet, Said::Has));
}
