//! The shared parts of a program that has them in one of its cases only.
//!
//! 1. In its case, a `Live` does what it does alone: after each message its readings are the same, the program's
//!    sources are its sources under the program's slots, and the program's unanswered writes are its own.
//! 2. A message for it changes nothing in a state that has none.
//! 3. What was asked for one talk is not heard by the next one, when one message puts the second in the place of the
//!    first and both speak to a holder of the same name.
//! 4. A letter that was refused is not sent again until the network asks for a try, and another letter is sent at once.
//! 5. From a fault to the holder's next answer, what is read changes only by a press: a try that nobody asked for changes
//!    nothing, a write does not take the words at the foot away, and a press reads as `Trying` with the same fault.
//! 6. An answer that reads ends every fault but a refusal. A refusal ends when the holder takes the letter, or when nothing
//!    is left to give it, whoever brought that; until then what the holder brings changes neither the fault nor who asked.

mod toy;

use std::collections::BTreeMap;

use prodrome_json::FromJson;
use proptest::prelude::*;
use serde_json::{Value, json};
use viewtree::gap::Unkept;
use viewtree::host::{Host, Hosted};
use viewtree::live::{self, Fault, Heard, Live, Reach, Refusal, Source, Spoken, Syncing};
use viewtree::node::text;
use viewtree::page::{Input, Reply};
use viewtree::replica::{Computes, Over, Store as _};
use viewtree::state::{Holder, Known, Update};
use viewtree::{Frontier, Handle, Kinded, Node, Parts, Program, ReadAt, Sealed, Subs};

use toy::{Entry, Held, Marks, RECORD, REFUSED_FROM, Record, TALLY, Tally, record};

#[derive(Parts)]
#[store(Held)]
#[expect(
    dead_code,
    reason = "a struct of parts names them; it is never a value"
)]
struct Talk {
    #[place(shared = "toy")]
    marks: Marks,
    #[place(shared = "toy")]
    tally: Tally,
}

fn talk() -> Live<Talk> {
    Live::start(TalkReplica {
        store: Held::default(),
        marks: Computes::tab(),
        tally: Computes::server(TALLY),
    })
}

/// A program of two cases.
#[derive(Clone)]
enum Hall {
    Street,
    Room { id: u8, talk: Box<Live<Talk>> },
}

#[derive(Clone)]
enum Msg {
    Enter(u8),
    Leave,
    Talk(live::Msg<Talk>),
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Slot {
    Talk(u8, live::Slot),
}

impl Kinded for Slot {
    fn kind(&self) -> &'static str {
        match self {
            Self::Talk(_, slot) => slot.kind(),
        }
    }
}

impl Program for Hall {
    type Model = Hall;
    type Msg = Msg;
    type Effect = ();
    type Flags = ();
    type Slot = Slot;
    type Sub = Source<Vec<Entry>>;

    fn init((): ()) -> (Hall, Vec<()>) {
        (Hall::Street, Vec::new())
    }

    fn update(hall: &mut Hall, msg: Msg) -> Vec<()> {
        match (msg, &mut *hall) {
            (Msg::Enter(id), _) => {
                *hall = Hall::Room {
                    id,
                    talk: Box::new(talk()),
                }
            }
            (Msg::Leave, _) => *hall = Hall::Street,
            (Msg::Talk(msg), Hall::Room { talk, .. }) => talk.step(msg),
            (Msg::Talk(_), Hall::Street) => {}
        }
        Vec::new()
    }

    fn view(hall: &Hall) -> Node<Msg> {
        text(match hall {
            Hall::Street => "nobody".to_owned(),
            Hall::Room { talk, .. } => read(talk),
        })
    }

    fn sealed(hall: &Hall) -> Sealed {
        match hall {
            Hall::Street => Sealed::default(),
            Hall::Room { talk, .. } => talk.sealed(),
        }
    }

    fn subscriptions(hall: &Hall) -> Subs<Slot, Self::Sub> {
        match hall {
            Hall::Street => Subs::new(),
            Hall::Room { id, talk } => talk
                .sources()
                .map(|slot| Slot::Talk(*id, slot), |source| source),
        }
    }
}

/// The program's own input: to enter a room.
#[derive(FromJson)]
struct Enter {
    enter: u8,
}

impl Frontier for Enter {
    fn at(&self) -> ReadAt {
        ReadAt::Unsaid
    }
}

fn hears(slot: Option<Slot>, heard: Heard<toy::Answer, Refusal>) -> Option<Msg> {
    let Slot::Talk(_, slot) = slot?;
    slot.hears(heard).map(live::Msg::Heard).map(Msg::Talk)
}

impl Hosted for Hall {
    type Told = ();
    fn told((): (), _: impl FnMut(Slot) -> Handle) {}

    type Input = Input<Enter>;
    fn input(input: Self::Input, ask: impl FnOnce(Handle) -> Option<Slot>) -> Option<Msg> {
        match input.heard() {
            Ok((handle, heard)) => hears(ask(handle), heard),
            Err(Enter { enter }) => Some(Msg::Enter(enter)),
        }
    }

    type Reply = Reply<Enter>;
    fn reply(
        reply: Self::Reply,
        text: Vec<u8>,
        ask: impl FnOnce(Handle) -> Option<Slot>,
    ) -> Option<Msg> {
        match reply.stored() {
            Ok((handle, _)) => hears(ask(handle), Heard::read(&text)),
            Err(Enter { enter }) => Some(Msg::Enter(enter)),
        }
    }
}

fn read(talk: &Live<Talk>) -> String {
    let known: &Known<Talk> = talk.known().expect("the toy store never fails");
    format!("{:?} {:?}", known.marks, known.tally)
}

/// A message for the talk, as proptest prints it.
#[derive(Debug, Clone)]
enum Step {
    Mark(u8, u64),
    Undoably(u8, u64),
    Undo(u64),
    Try,
    Heard(Heard<toy::Answer, String>),
    Device(Heard<toy::Answer, Unkept>),
}

impl Step {
    fn msg(self) -> live::Msg<Talk> {
        match self {
            Self::Mark(row, at) => live::Msg::Write(Talk::marks(row), at),
            Self::Undoably(row, at) => {
                live::Msg::Write(Update::undoable::<TalkMarks>("Marked.", [(row, row)]), at)
            }
            Self::Undo(at) => live::Msg::Undo(at),
            Self::Try => live::Msg::Try,
            Self::Heard(heard) => live::Msg::Heard(Spoken::Other(RECORD.to_owned(), heard)),
            Self::Device(heard) => live::Msg::Heard(Spoken::Device(heard)),
        }
    }
}

/// What a holder says, when it refuses for one of `why`.
fn heard<W: Clone + std::fmt::Debug + 'static>(
    why: &'static [W],
) -> impl Strategy<Value = Heard<toy::Answer, W>> {
    let answer = prop::collection::vec(row(), 0..4).prop_map(|rows| {
        let mut held = Held::default();
        for row in rows {
            held.seal(&row, 0, Over::Screen(&held.heads().expect("heads")))
                .expect("the toy store seals");
        }
        let mut place = Record::default();
        let letters = held.letters().expect("the toy store writes letters");
        place.take(&letters[&record()]);
        Heard::Took(place.answer(&[TALLY.to_owned()]))
    });
    prop_oneof![
        3 => answer,
        1 => Just(Heard::Unreached),
        1 => Just(Heard::Garbled),
        1 => prop::sample::select(why).prop_map(Heard::Refused),
        1 => Just(Heard::Online),
    ]
}

fn row() -> impl Strategy<Value = u8> {
    prop_oneof![0u8..6, REFUSED_FROM..REFUSED_FROM + 2]
}

fn step() -> impl Strategy<Value = Step> {
    static WORDS: [String; 1] = [String::new()];
    prop_oneof![
        3 => (row(), 0u64..99).prop_map(|(row, at)| Step::Mark(row, at)),
        1 => (row(), 0u64..99).prop_map(|(row, at)| Step::Undoably(row, at)),
        1 => (0u64..99).prop_map(Step::Undo),
        1 => Just(Step::Try),
        3 => heard(&WORDS).prop_map(Step::Heard),
        2 => heard(&[Unkept::NoRoom, Unkept::Barred]).prop_map(Step::Device),
    ]
}

proptest! {
    #[test]
    fn in_its_case_a_live_does_what_it_does_alone(steps in prop::collection::vec(step(), 0..30)) {
        let mut alone = talk();
        let mut hall = Hall::Street;
        Hall::update(&mut hall, Msg::Enter(3));
        for step in steps {
            alone.step(step.clone().msg());
            Hall::update(&mut hall, Msg::Talk(step.msg()));
            let Hall::Room { talk, .. } = &hall else { panic!("a message for the talk left the room") };
            prop_assert_eq!(read(talk), read(&alone));
            prop_assert_eq!(Hall::sealed(&hall), alone.sealed());
            prop_assert_eq!((talk.device(), talk.other(RECORD)), (alone.device(), alone.other(RECORD)));
            let own = alone.sources();
            let sources = Hall::subscriptions(&hall);
            prop_assert_eq!(sources.iter().count(), own.iter().count());
            for (slot, source) in own.iter() {
                prop_assert_eq!(sources.get(&Slot::Talk(3, slot.clone())), Some(source));
            }
        }
    }

    #[test]
    fn a_message_for_a_live_that_is_not_there_changes_nothing(steps in prop::collection::vec(step(), 0..9)) {
        let mut hall = Hall::Street;
        Hall::update(&mut hall, Msg::Enter(3));
        Hall::update(&mut hall, Msg::Leave);
        for step in steps {
            Hall::update(&mut hall, Msg::Talk(step.msg()));
            prop_assert!(matches!(hall, Hall::Street));
        }
    }
}

proptest! {
    /// A letter is sent when it differs from the one before it, or when the network asks for a try: a refusal, and what
    /// the holder brings while it refuses, never send the same one again.
    #[test]
    fn a_letter_is_sent_once_for_each_change_and_each_try(steps in prop::collection::vec(step(), 0..40)) {
        let mut talk = talk();
        let told = |talk: &Live<Talk>| match talk.sources().get(&live::Slot::Store(record())) {
            Some(Source::Store(telling)) => telling.syncing.clone(),
            other => panic!("the record is always told something: {other:?}"),
        };
        let mut newest = None;
        for step in steps {
            let was = told(&talk);
            // An answer of a holder that was away shows that it is there, and one that took what it refused, that it takes.
            let tried = match &step {
                Step::Heard(Heard::Online) | Step::Try => true,
                Step::Heard(Heard::Took(answer)) => match &was {
                    Syncing::Wait => true,
                    Syncing::Listen { letter } => letter.iter().all(|entry| says(answer, entry)),
                    Syncing::Send { .. } => false,
                },
                Step::Heard(Heard::Garbled | Heard::Unreached | Heard::Refused(_))
                | Step::Mark(..)
                | Step::Undoably(..)
                | Step::Undo(_)
                | Step::Device(_) => false,
            };
            talk.step(step.msg());
            let now = told(&talk);
            if let Syncing::Send { letter, .. } = &now {
                let stands = matches!(was, Syncing::Send { .. });
                prop_assert!(stands || tried || newest.as_ref() != Some(letter), "{was:?}, then {now:?}");
            }
            if let Syncing::Send { letter, .. } | Syncing::Listen { letter } = now {
                newest = Some(letter);
            }
        }
    }
}

/// Whether the answer says what became of the write.
fn says(answer: &toy::Answer, entry: &Entry) -> bool {
    answer.log.iter().any(|held| held.key == entry.key) || answer.refused.contains_key(&entry.key)
}

/// Where a holder is after `heard` of it, when `waits` says whether a write of the person's still waits for the record.
fn after<W: Clone>(reach: Reach<W>, heard: Heard<toy::Answer, W>, waits: bool) -> Reach<W> {
    match heard {
        Heard::Took(_) => match reach {
            Reach::Failed(Fault::Refused(_)) | Reach::Trying(Fault::Refused(_)) if waits => reach,
            Reach::Here | Reach::Failed(_) | Reach::Trying(_) => Reach::Here,
        },
        Heard::Garbled => Reach::Failed(Fault::Garbled),
        Heard::Unreached => Reach::Failed(Fault::Away),
        Heard::Refused(why) => Reach::Failed(Fault::Refused(why)),
        Heard::Online => reach,
    }
}

/// Where a holder is once the person asked for a try.
fn pressed<W>(reach: Reach<W>) -> Reach<W> {
    match reach {
        Reach::Here => Reach::Here,
        Reach::Failed(fault) | Reach::Trying(fault) => Reach::Trying(fault),
    }
}

proptest! {
    #[test]
    fn what_is_wrong_with_a_holder_stands_until_it_answers(steps in prop::collection::vec(step(), 0..40)) {
        let mut talk = talk();
        let foot = |talk: &Live<Talk>| talk.waits().map(str::to_owned);
        let device = |talk: &Live<Talk>| talk.device().expect("the toy store never fails");
        let other = |talk: &Live<Talk>| talk.other(RECORD).expect("the toy store never fails");
        for step in steps {
            let (words, shown) = (foot(&talk), read(&talk));
            let (kept, record) = (device(&talk), other(&talk));
            let waited = !talk.sealed().unanswered.is_empty();
            talk.step(step.clone().msg());
            let waits = !talk.sealed().unanswered.is_empty();
            match step {
                Step::Heard(Heard::Online) | Step::Device(Heard::Online) => {
                    prop_assert_eq!((foot(&talk), read(&talk)), (words, shown));
                    prop_assert_eq!((device(&talk), other(&talk)), (kept, record));
                }
                Step::Try => {
                    prop_assert_eq!((foot(&talk), read(&talk)), (words, shown));
                    prop_assert_eq!((device(&talk), other(&talk)), (pressed(kept), pressed(record)));
                }
                Step::Mark(..) | Step::Undoably(..) | Step::Undo(_) => {
                    prop_assert!(words.is_none() || foot(&talk).is_some(), "{words:?} went");
                    prop_assert_eq!((device(&talk), other(&talk)), (kept, record));
                }
                Step::Heard(heard) => {
                    prop_assert_eq!(device(&talk), kept);
                    prop_assert_eq!(other(&talk), after(record, heard, waits));
                }
                Step::Device(heard) => {
                    // The device can bring what the record told another tab, and then nothing is left to give the record.
                    let given = waited && !waits;
                    let record = match record {
                        Reach::Failed(Fault::Refused(_)) | Reach::Trying(Fault::Refused(_)) if given => Reach::Here,
                        Reach::Here | Reach::Failed(_) | Reach::Trying(_) => record,
                    };
                    prop_assert_eq!(other(&talk), record);
                    prop_assert_eq!(device(&talk), after(kept, heard, waits));
                }
            }
        }
    }
}

/// A holder refuses only for a reason of its own, and this device keeps the reason that it gives.
#[test]
fn a_holder_refuses_for_its_own_reasons() {
    let unkept = || Heard::<toy::Answer, _>::Refused(Refusal::Unkept(Unkept::NoRoom));
    let words = || Heard::<toy::Answer, _>::Refused(Refusal::Words("No.".to_owned()));
    let device = || live::Slot::Store(Holder::Device);
    let other = || live::Slot::Store(record());
    assert_eq!(device().hears(words()), None);
    assert_eq!(other().hears(unkept()), None);

    let mut talk = talk();
    for spoken in [device().hears(unkept()), other().hears(words())] {
        talk.step(live::Msg::Heard(spoken.expect("its own reason")));
    }
    let full = || Fault::Refused(Unkept::NoRoom);
    assert_eq!(talk.device(), Ok(Reach::Failed(full())));
    let no = Fault::Refused("No.".to_owned());
    assert_eq!(talk.other(RECORD), Ok(Reach::Failed(no)));
}

fn subs(host: &mut Host<Hall>) -> Value {
    serde_json::from_str(&host.subs().expect("subs write")).expect("subs read")
}

/// Both talks speak to a holder of one name, so only the talk's own name in the slot tells them apart. The first one's
/// source stops, and its handle then names nothing.
#[test]
fn what_was_asked_for_one_talk_is_not_heard_by_the_next() {
    let (mut host, _) = Host::<Hall>::start("null").expect("flags");
    let enter = |host: &mut Host<Hall>, id: u8| {
        host.input(&json!({"enter": id}).to_string())
            .expect("reads");
        subs(host)
    };
    let first = enter(&mut host, 1)[0]["slot"].clone();
    let next = enter(&mut host, 2);
    assert_eq!(next[0]["type"], "Stop", "the first talk's source: {next}");
    let second = next[1]["slot"].clone();
    assert_ne!(first, second);

    let answer =
        json!({"log": [{"key": "w0000", "row": 7}], "refused": {}, "values": {"tally": 1}});
    let mut hears = |slot: &Value| {
        let stored = json!({"type": "Stored", "ask": slot, "at": 0, "whose": "Outside"});
        host.reply(&stored.to_string(), answer.to_string().into_bytes())
            .expect("reads")
            .is_some()
    };
    assert!(!hears(&first), "the answer that came late");
    assert!(hears(&second), "the answer to the talk that runs");
}

/// What [`Update::made_over`] says reaches the store with each change that it was said of, a held one and an offered one
/// too, and with no other. What an Undo writes is made over the screen.
#[test]
fn heads_that_an_update_names_reach_the_store_with_its_writes_and_not_with_its_undo() {
    let row = BTreeMap::from([("log".to_owned(), vec!["drawn".to_owned()])]);
    let offered = Update::undoable::<TalkMarks>("Marked.", [(3, 3)]);
    let held = Update::held("Paid.", 1, [4]);
    let update = Talk::marks(1).made_over(&row).then(Talk::marks(2));
    let mut talk = talk();
    talk.step(live::Msg::Write(update, 0));
    talk.step(live::Msg::Write(held.then(offered).made_over(&row), 0));
    talk.step(live::Msg::Undo(0));
    let keys: Vec<String> = talk
        .sealed()
        .unanswered
        .into_iter()
        .map(|key| key.0)
        .collect();
    assert_eq!(
        keys,
        [
            "w0000 over drawn",
            "w0001",
            "w0002 over drawn",
            "w0003 over drawn",
            "w0004",
        ]
    );
}
