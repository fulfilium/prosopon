//! Laws G, O and H of `docs/one-machine.md`, against the page runtime with a store kept as data. The page has two
//! shared parts on one store: the marks, which the tab folds, and the tally, which the server computes.
//!
//! G. The gap of each shared part is one entry for each of the person's own writes the store of record's frontier
//!    does not cover: `Refused` with the store's words when it refused it, else `Going` while the store is reachable
//!    and `KeptHere` while it is not. There is one frontier for the store, and an answer of either kind raises it: the
//!    chain the store sends, and the heads of a value it computed. A view part has no gap.
//! O. A part the server computes ends at the newest answer, whatever order the answers arrive in.
//! H. What the page reads right after an act is the act's events applied to what it read before, for a part of
//!    either kind. For the tally, `viewtree::laws::lens` checks `apply(e, f(S)) = f(S with e)`: once the store takes
//!    the writes, its answer is what the page already read.
//!
//! Beside them, the runtime's `Store` source is what it sends while the store is reachable: the writes neither taken
//! nor refused, oldest first, and the tally while no answer has come or the frontier is newer than the answer kept.
//! While the store is out of reach it is a wait. A tick or a view part's event never moves it.

mod toy;

use std::collections::{BTreeMap, BTreeSet};
use std::convert::Infallible;

use proptest::prelude::*;
use viewtree::gap::OFFLINE;
use viewtree::laws::lens;
use viewtree::node::text;
use viewtree::page::{Heard, Msg, Page, Paged, Slot, Syncing, Writes};
use viewtree::program::Program;
use viewtree::replica::{Computes, Store as _};
use viewtree::state::{Gap, Known, ObjectKey, Set, Unsettled, Update};
use viewtree::{Node, Parts, Runtime, SubPatch};

use toy::{Answer, Entry, Held, LOG, Marks, REFUSED_FROM, Record, TALLY, Tally, Valued};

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
            Act::Tick(now) => Board::now(now),
            Act::Type(words) => Board::draft(words),
        };
        (update, Vec::new())
    }

    fn view(known: &Known<Board>) -> Node<Act> {
        text(format!("{:?} {}", known.marks.value, known.tally.value))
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
    /// The store takes the first `n` objects of the send now going, and answers it.
    Answer(usize),
    /// An answer sent before arrives again, late.
    Late(usize),
    /// The store sends only the tally, over the first `n` writes of its chain.
    Value(usize),
    Unreached,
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
    frontier: BTreeSet<String>,
    /// The tally over the longest chain heard of.
    newest: Option<Valued>,
    online: bool,
}

impl Account {
    fn heard(&mut self, answer: &Answer) {
        if answer.log.len() > self.log.len() {
            self.log.clone_from(&answer.log);
        }
        self.refused.extend(answer.refused.clone());
        self.frontier
            .extend(answer.log.iter().map(|entry| entry.key.clone()));
        if let Some(valued) = answer.values.get(TALLY) {
            self.frontier.extend(valued.heads.iter().cloned());
            if self
                .newest
                .as_ref()
                .is_none_or(|old| valued.heads.len() > old.heads.len())
            {
                self.newest = Some(valued.clone());
            }
        }
        self.online = true;
    }

    fn held(&self) -> impl Iterator<Item = &(ObjectKey, u8, u64)> {
        self.writes
            .iter()
            .filter(|(key, ..)| !self.refused.contains_key(&key.0))
    }

    fn gap<K: Clone>(&self, row: impl Fn(u8) -> K) -> BTreeMap<ObjectKey, Unsettled<K>> {
        self.writes
            .iter()
            .filter(|(key, ..)| !self.frontier.contains(&key.0))
            .map(|(key, written, at)| {
                let gap = match (self.refused.get(&key.0), self.online) {
                    (Some(words), _) => Gap::Refused {
                        words: words.clone(),
                    },
                    (None, true) => Gap::Going,
                    (None, false) => Gap::KeptHere,
                };
                (
                    key.clone(),
                    Unsettled {
                        row: row(*written),
                        at: *at,
                        gap,
                    },
                )
            })
            .collect()
    }

    fn marks(&self) -> BTreeSet<u8> {
        let held = self.log.iter().map(|entry| entry.row);
        held.chain(self.held().map(|(_, row, _)| *row)).collect()
    }

    fn tally(&self) -> (u64, Option<Vec<String>>) {
        let (base, under) = match &self.newest {
            Some(valued) => (valued.value, valued.heads.clone()),
            None => (0, Vec::new()),
        };
        let open = self.held().filter(|(key, ..)| !under.contains(&key.0));
        (
            base + open.count() as u64,
            self.newest.as_ref().map(|valued| valued.heads.clone()),
        )
    }

    fn syncing(&self) -> Syncing<Entry> {
        let mut open: Vec<_> = self
            .writes
            .iter()
            .filter(|(key, ..)| {
                !self.frontier.contains(&key.0) && !self.refused.contains_key(&key.0)
            })
            .collect();
        open.sort_by_key(|(_, _, at)| *at);
        let asks = match &self.newest {
            None => true,
            Some(valued) => self.frontier.len() > valued.heads.len(),
        };
        if self.online {
            Syncing::Send {
                objects: open
                    .into_iter()
                    .map(|(key, row, _)| Entry {
                        key: key.0.clone(),
                        row: *row,
                    })
                    .collect(),
                readings: asks.then(|| TALLY.to_owned()).into_iter().collect(),
            }
        } else {
            Syncing::Wait
        }
    }
}

type Running = Runtime<Paged<Board>>;

fn known(runtime: &Running) -> Known<Board> {
    runtime
        .model()
        .known()
        .expect("the toy store never fails")
        .clone()
}

fn syncing(runtime: &Running) -> Option<Syncing<Entry>> {
    runtime.active().get(&Slot::<Infallible>::Store).cloned()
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
        let mut account = Account { online: true, ..Account::default() };
        for step in steps {
            let before = known(&runtime);
            let msg = match &step {
                Step::Act(act) => Msg::Act(act.clone()),
                Step::Answer(n) => {
                    let Some(Syncing::Send { objects, readings }) = syncing(&runtime) else { continue };
                    record.take(&objects[..(*n).min(objects.len())]);
                    let answer = record.answer(&readings);
                    sent.push(answer.clone());
                    account.heard(&answer);
                    Msg::Store(Heard::Took(answer))
                }
                Step::Late(i) => {
                    let Some(answer) = sent.get(*i).cloned() else { continue };
                    account.heard(&answer);
                    Msg::Store(Heard::Took(answer))
                }
                Step::Value(n) => {
                    let answer = Answer {
                        log: Vec::new(),
                        refused: BTreeMap::new(),
                        values: BTreeMap::from([(TALLY.to_owned(), record.tally(*n))]),
                    };
                    account.heard(&answer);
                    Msg::Store(Heard::Took(answer))
                }
                Step::Unreached => {
                    account.online = false;
                    Msg::Store(Heard::Unreached)
                }
                Step::Online => {
                    account.online = true;
                    Msg::Store(Heard::Online)
                }
            };
            let frame = runtime.send(msg);
            let after = known(&runtime);

            // H, for a part of either kind.
            match &step {
                Step::Act(Act::Mark(row)) => {
                    let key = ObjectKey(format!("w{:04}", account.writes.len()));
                    account.writes.push((key, *row, before.now.value));
                    let mut marks = before.marks.value.clone();
                    marks.insert(*row);
                    prop_assert_eq!(&after.marks.value, &marks);
                    prop_assert_eq!(after.tally.value, before.tally.value + 1);
                }
                Step::Act(Act::Tick(now)) => prop_assert_eq!(after.now.value, *now),
                Step::Act(Act::Type(words)) => prop_assert_eq!(&after.draft.value, words),
                Step::Answer(_) | Step::Late(_) | Step::Value(_) | Step::Unreached | Step::Online => {
                    prop_assert_eq!(after.now.value, before.now.value);
                    prop_assert_eq!(&after.draft.value, &before.draft.value);
                }
            }
            prop_assert_eq!(&after.marks.value, &account.marks());
            let (tally, at) = account.tally();
            prop_assert_eq!(after.tally.value, tally);
            prop_assert_eq!(&after.tally.at, &at.map(heads));

            // G, over both kinds, with one frontier.
            prop_assert_eq!(&after.marks.gap, &account.gap(|row| row));
            prop_assert_eq!(&after.tally.gap, &account.gap(|_| ()));
            prop_assert!(after.now.gap.is_empty() && after.draft.gap.is_empty());
            prop_assert!(after.now.at.is_none() && after.draft.at.is_none());

            // The source.
            prop_assert_eq!(syncing(&runtime), Some(account.syncing()));
            if matches!(step, Step::Act(Act::Tick(_) | Act::Type(_))) {
                let moved = frame.subs.iter().any(|p| {
                    matches!(p, SubPatch::Start { slot: Slot::Store, .. } | SubPatch::Stop { slot: Slot::Store })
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
            let answer = Answer {
                log: record.log[..cut].to_vec(),
                refused: BTreeMap::new(),
                values: BTreeMap::from([(TALLY.to_owned(), record.tally(cut))]),
            };
            runtime.send(Msg::Store(Heard::Took(answer)));
        }
        let newest = record.tally(rows.len());
        let tally = known(&runtime).tally;
        prop_assert_eq!(tally.value, newest.value);
        prop_assert_eq!(tally.at, Some(heads(newest.heads)));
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
            held.seal(row, at as u64).expect("a toy write seals");
        }
        let sent: Vec<Entry> = held
            .own()
            .expect("own writes")
            .iter()
            .take(taken)
            .map(|own| held.object(&own.key).expect("held"))
            .collect();
        record.take(&sent);
        held.join(&record.answer(&[])).expect("a toy answer joins");
        prop_assert_eq!(lens::<_, Tally>(&held, toy::tally, &mark), Ok(()));
    }
}

fn drawn(runtime: &Running) -> String {
    Paged::<Board>::view(runtime.model()).words()
}

/// The root says writes are kept on this device when there is one kept, and says nothing before it and after it.
#[test]
fn the_root_draws_the_offline_line_while_a_write_is_kept_here() {
    let (mut runtime, _) = Running::start(());
    assert!(!drawn(&runtime).contains(OFFLINE), "no write: no line");
    runtime.send(Msg::Store(Heard::Unreached));
    runtime.send(Msg::Act(Act::Mark(1)));
    assert!(drawn(&runtime).contains(OFFLINE), "kept on this device");
    runtime.send(Msg::Store(Heard::Online));
    assert!(
        !drawn(&runtime).contains(OFFLINE),
        "back online: going, no line"
    );
}
