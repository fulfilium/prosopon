//! Laws H and G of `docs/one-machine.md`, against the page runtime with a replica and a store kept as data.
//!
//! H. What the page reads right after an act is the act's events applied to what it read before: a shared
//!    part's from the replica with the write in its overlay, a view part's in place.
//! G. The gap of the shared part is one entry for each of the person's own writes the store has not taken:
//!    `Refused` with the store's words when it refused it, else `Going` while the store is reachable and
//!    `KeptHere` while it is not. A view part has no gap.
//!
//! Beside them, the runtime's `Store` source is what it sends: the writes neither taken nor refused, oldest first
//! (none is a read), while the store is reachable, and a wait for the network while it is not. A tick or a view
//! part's event never moves it.
//!
//! R. With nothing to send, the store's answer of what another replica wrote is in what the page reads.

use std::collections::{BTreeMap, BTreeSet};

use proptest::prelude::*;
use viewtree::node::text;
use viewtree::page::{Heard, Msg, Page, Paged, Reading, Replica, Slot, Sub, Syncing};
use viewtree::state::{Gap, Known, ObjectKey, Part, Set, Unsettled, Update, Writers};
use viewtree::{Node, Parts, Runtime, SubPatch};

/// Rows marked on: any two marks give the same rows in either order.
struct Marks;

impl Part for Marks {
    type Value = BTreeSet<u8>;
    type Event = u8;
    type Key = u8;
    const WRITERS: Writers = Writers::Commute;
    fn apply(value: &mut BTreeSet<u8>, row: &u8) {
        value.insert(*row);
    }
    fn key(row: &u8) -> u8 {
        *row
    }
}

#[derive(Parts)]
#[expect(
    dead_code,
    reason = "a struct of parts names them; it is never a value"
)]
struct Board {
    #[place(shared = "test")]
    marks: Marks,
    #[place(view)]
    now: Set<u64>,
    #[place(view)]
    draft: Set<String>,
}

/// The store refuses a mark on a row at or past this one.
const REFUSED_FROM: u8 = 200;
const NO: &str = "No such row.";

/// The store's answer to a send: the writes it took and those it refused.
#[derive(Debug, Clone, PartialEq)]
struct Answer {
    taken: Vec<ObjectKey>,
    refused: Vec<(ObjectKey, String)>,
    /// The rows other replicas marked, which the store holds.
    others: BTreeSet<u8>,
}

/// The person's writes, in the order sealed, and the store's last word on each.
#[derive(Debug, Clone, Default)]
struct Held {
    own: Vec<(ObjectKey, u8, u64)>,
    taken: BTreeSet<ObjectKey>,
    refused: BTreeMap<ObjectKey, String>,
    heard: BTreeSet<u8>,
}

impl Replica for Held {
    type Part = Marks;
    type Object = (ObjectKey, u8);
    type Answer = Answer;

    fn seal(&mut self, row: &u8, at: u64) -> Result<(), String> {
        let key = ObjectKey(format!("w{:04}", self.own.len()));
        self.own.push((key, *row, at));
        Ok(())
    }

    fn read(&self) -> Result<Reading<Marks>, String> {
        Ok(Reading {
            value: self
                .own
                .iter()
                .filter(|(key, ..)| !self.refused.contains_key(key))
                .map(|(_, row, _)| *row)
                .chain(self.heard.iter().copied())
                .collect(),
            own: self
                .own
                .iter()
                .map(|(key, row, at)| (key.clone(), (*row, *at)))
                .collect(),
            settled: self.taken.clone(),
            refused: self.refused.clone(),
        })
    }

    fn object(&self, key: &ObjectKey) -> Result<(ObjectKey, u8), String> {
        self.own
            .iter()
            .find(|(k, ..)| k == key)
            .map(|(k, row, _)| (k.clone(), *row))
            .ok_or_else(|| format!("no write {}", key.0))
    }

    fn join(&mut self, answer: Answer) -> Result<(), String> {
        self.taken.extend(answer.taken);
        self.refused.extend(answer.refused);
        self.heard.extend(answer.others);
        Ok(())
    }
}

/// The store of record: it takes what it is sent, but a mark past the board.
fn store(objects: &[(ObjectKey, u8)]) -> Answer {
    let (refused, taken): (Vec<_>, Vec<_>) =
        objects.iter().partition(|(_, row)| *row >= REFUSED_FROM);
    Answer {
        taken: taken.into_iter().map(|(key, _)| key.clone()).collect(),
        refused: refused
            .into_iter()
            .map(|(key, _)| (key.clone(), NO.to_owned()))
            .collect(),
        others: BTreeSet::new(),
    }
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
    type Replica = Held;
    type Slot = ();
    type Sub = ();

    fn init((): ()) -> (Held, Vec<()>) {
        (Held::default(), Vec::new())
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
        text(format!("{:?}", known.marks.value))
    }

    fn now(known: &Known<Board>) -> u64 {
        known.now.value
    }
}

/// What the person and the world do.
#[derive(Debug, Clone)]
enum Step {
    Act(Act),
    /// The store takes the first `n` objects of the send now going, and answers.
    Answer(usize),
    Unreached,
    Online,
}

fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        3 => prop_oneof![0u8..8, REFUSED_FROM..REFUSED_FROM + 2].prop_map(|row| Step::Act(Act::Mark(row))),
        1 => (0u64..1_000).prop_map(|now| Step::Act(Act::Tick(now))),
        1 => "[a-c]{0,3}".prop_map(|w| Step::Act(Act::Type(w))),
        2 => (0usize..4).prop_map(Step::Answer),
        1 => Just(Step::Unreached),
        1 => Just(Step::Online),
    ]
}

/// The laws' own account: every write made, and where the store left it.
#[derive(Default)]
struct Account {
    writes: Vec<(ObjectKey, u8, u64)>,
    fate: BTreeMap<ObjectKey, Option<String>>,
    online: bool,
}

impl Account {
    fn gap(&self) -> BTreeMap<ObjectKey, Unsettled<u8>> {
        self.writes
            .iter()
            .filter_map(|(key, row, at)| {
                let gap = match (self.fate.get(key), self.online) {
                    (Some(None), _) => return None,
                    (Some(Some(words)), _) => Gap::Refused {
                        words: words.clone(),
                    },
                    (None, true) => Gap::Going,
                    (None, false) => Gap::KeptHere,
                };
                Some((
                    key.clone(),
                    Unsettled {
                        row: *row,
                        at: *at,
                        gap,
                    },
                ))
            })
            .collect()
    }

    fn syncing(&self) -> Syncing<(ObjectKey, u8)> {
        let mut open: Vec<_> = self
            .writes
            .iter()
            .filter(|(key, ..)| !self.fate.contains_key(key))
            .collect();
        open.sort_by_key(|(_, _, at)| *at);
        if self.online {
            Syncing::Send {
                objects: open
                    .into_iter()
                    .map(|(k, row, _)| (k.clone(), *row))
                    .collect(),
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
        .expect("the test replica never fails")
        .clone()
}

fn syncing(runtime: &Running) -> Option<Syncing<(ObjectKey, u8)>> {
    match runtime.active().get(&Slot::Store) {
        Some(Sub::Store(syncing)) => Some(syncing.clone()),
        Some(Sub::Page(())) | None => None,
    }
}

proptest! {
    #[test]
    fn laws_h_and_g(steps in prop::collection::vec(step(), 0..40)) {
        let (mut runtime, _) = Running::start(());
        let mut account = Account { online: true, ..Account::default() };
        for step in steps {
            let before = known(&runtime);
            let source = syncing(&runtime);
            let msg = match &step {
                Step::Act(act) => Msg::Act(act.clone()),
                Step::Answer(n) => {
                    let Some(Syncing::Send { objects }) = &source else { continue };
                    let answer = store(&objects[..(*n).min(objects.len())]);
                    for key in &answer.taken {
                        account.fate.insert(key.clone(), None);
                    }
                    for (key, words) in &answer.refused {
                        account.fate.insert(key.clone(), Some(words.clone()));
                    }
                    account.online = true;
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

            // H.
            let mut expected = before.clone();
            match &step {
                Step::Act(Act::Mark(row)) => {
                    let key = ObjectKey(format!("w{:04}", account.writes.len()));
                    account.writes.push((key, *row, before.now.value));
                    expected.marks.value.insert(*row);
                }
                Step::Act(Act::Tick(now)) => expected.now.value = *now,
                Step::Act(Act::Type(words)) => expected.draft.value.clone_from(words),
                Step::Answer(_) | Step::Unreached | Step::Online => {}
            }
            // An act adds to what was read; an answer drops only what the store refused.
            if matches!(step, Step::Act(_)) {
                prop_assert_eq!(&after.marks.value, &expected.marks.value);
            }
            let kept: BTreeSet<u8> = account
                .writes
                .iter()
                .filter(|(key, ..)| !matches!(account.fate.get(key), Some(Some(_))))
                .map(|(_, row, _)| *row)
                .collect();
            prop_assert_eq!(&after.marks.value, &kept);
            prop_assert_eq!(&after.now.value, &expected.now.value);
            prop_assert_eq!(&after.draft.value, &expected.draft.value);

            // G.
            prop_assert_eq!(&after.marks.gap, &account.gap());
            prop_assert!(after.now.gap.is_empty() && after.draft.gap.is_empty());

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
    /// R: a second replica writes, the page has nothing to send, and after the runtime's read its `Known` holds the
    /// second replica's write beside the page's own.
    #[test]
    fn law_r(own in prop::collection::btree_set(0u8..8, 0..4), theirs in prop::collection::btree_set(0u8..8, 1..4)) {
        let mut other = Held::default();
        for row in &theirs {
            other.seal(row, 0).unwrap();
        }
        let (mut runtime, _) = Running::start(());
        for row in &own {
            runtime.send(Msg::Act(Act::Mark(*row)));
        }
        let Some(Syncing::Send { objects }) = syncing(&runtime) else { panic!("the store is reachable") };
        let mut answer = store(&objects);
        prop_assert!(answer.refused.is_empty());
        runtime.send(Msg::Store(Heard::Took(answer.clone())));
        prop_assert_eq!(syncing(&runtime), Some(Syncing::Send { objects: Vec::new() }));
        answer.others = other.read().unwrap().value;
        runtime.send(Msg::Store(Heard::Took(answer)));
        prop_assert_eq!(known(&runtime).marks.value, &own | &theirs);
    }
}
