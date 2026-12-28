//! What a write of a page is made over. The page shows one value, which its server computes, and holds texts of the
//! store that came after that value. A write rests on what the person saw, and on nothing else that the page holds. The
//! person saw what the page shows, and what each of their own writes on it rests on, which they saw when they made it.

use std::collections::{BTreeMap, BTreeSet};

use prodrome::composed::{self, Composed};
use prodrome::event::{Actor, EventKind, TodoEvent, canonical, mk_created};
use prodrome::literal::Datetime;
use prodrome::reference::Todo;
use prodrome::schema::Schema;
use prodrome::schema::both::Both;
use prodrome::schema::side::Side;
use proptest::collection::vec;
use proptest::prelude::*;
use prosopon::Device;
use prosopon_store::objects::History;
use prosopon_store::office::{Asks, Office};
use prosopon_store::proof::{Session, Writer};
use prosopon_store::run::Run;
use prosopon_store::server::{Gives, Posted, SERVER, Says, Server, Stored, server};
use prosopon_store::shelf::{Folded, Recorded, Shelf};
use viewtree::Parts;
use viewtree::live::{Heard, Live, Msg, Slot, Source, Spoken, Syncing};
use viewtree::replica::{Computes, Holds, Over, Own, Store as _};
use viewtree::state::{Holder, ObjectKey, Part, Update, Writers};

type Kind = Composed<Todo>;
type Page = Shelf<Notes, Session, Server>;

/// What was written about each thing: each entry is one write, as "thing words".
#[derive(Clone)]
struct Notes;

impl Part for Notes {
    type Value = BTreeSet<String>;
    type Event = (String, String);
    type Key = String;
    const WRITERS: Writers = Writers::Commute;
    fn apply(value: &mut BTreeSet<String>, (thing, words): &(String, String)) {
        value.insert(format!("{thing} {words}"));
    }
    fn key((thing, _): &(String, String)) -> String {
        thing.clone()
    }
}

impl Recorded for Notes {
    type Kind = Kind;
    fn print(
        (thing, words): &(String, String),
        at: Datetime,
        actor: &str,
    ) -> Result<String, String> {
        let made = mk_created::<Todo>(thing, at, actor, words, "").map_err(|e| e.to_string())?;
        Ok(canonical(
            &Both::<_, prodrome::definitions::Definitions>::of(Side::Left(made)),
        ))
    }
    fn event(recorded: &Kind) -> Option<(String, String)> {
        match recorded.side() {
            Side::Left(TodoEvent {
                kind: EventKind::Created { text, .. },
                header,
                ..
            }) => Some((header.todo.to_string(), text.clone())),
            Side::Left(_) | Side::Right(_) => None,
        }
    }
}

impl Folded<Notes> for Notes {
    fn read(history: &History<'_, Kind, Session>) -> Result<BTreeSet<String>, String> {
        let events = history.events()?.filter_map(Self::event);
        Ok(events
            .map(|(thing, words)| format!("{thing} {words}"))
            .collect())
    }
}

#[derive(Parts)]
#[store(Page)]
#[expect(dead_code, reason = "a struct of parts is never a value")]
struct State {
    #[place(shared = "store")]
    notes: Notes,
}

#[derive(Debug, Clone)]
enum Step {
    /// Somebody else writes about a thing at the server.
    Elsewhere(&'static str),
    /// The person writes about a thing on another device, which shows all that the server holds.
    Laptop(&'static str),
    /// The person writes about each of these, in one press.
    Press(Vec<(&'static str, bool)>),
    /// The page and the server speak. The value comes with the texts, or the texts come alone.
    Speak { value: bool },
}

fn thing() -> impl Strategy<Value = &'static str> {
    prop::sample::select(vec!["milk", "eggs"])
}

fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        thing().prop_map(Step::Elsewhere),
        thing().prop_map(Step::Laptop),
        vec((thing(), any::<bool>()), 1..3).prop_map(Step::Press),
        any::<bool>().prop_map(|value| Step::Speak { value }),
    ]
}

/// The server refuses what says "bad".
fn no_bad(event: &Kind) -> Option<String> {
    Notes::event(event)
        .is_some_and(|(_, words)| words.starts_with("bad"))
        .then(|| "Not that.".to_owned())
}

fn vocabulary() -> <Kind as Schema>::Vocabulary {
    composed::vocabulary::<Todo>().expect("admits")
}

fn writer(run: u8, actor: &str) -> Writer<()> {
    Writer::session(Run::from([run; 32]), actor, 0).expect("an actor")
}

fn shown(page: &Live<State>) -> BTreeSet<String> {
    page.known().expect("the page runs").notes.value.clone()
}

/// The letter that the page has for its server.
fn letter(page: &Live<State>) -> Posted {
    let sources = page.sources();
    let slot = Slot::Store(Holder::Other(SERVER.to_owned()));
    match sources.get(&slot) {
        Some(Source::Store(telling)) => match &telling.syncing {
            Syncing::Send { letter, .. } => server_letter(letter).clone(),
            Syncing::Listen { .. } | Syncing::Wait => panic!("the server is in reach"),
        },
        Some(Source::Undo(_) | Source::Waits(_)) | None => panic!("the page speaks to its server"),
    }
}

/// The entries of `saw` about the thing that `entry` is about.
fn about(entry: &str, saw: &BTreeSet<String>) -> BTreeSet<String> {
    let same = |other: &&String| other[..4] == entry[..4];
    saw.iter().filter(same).cloned().collect()
}

/// What the person saw who has `shown` before them: that, and what their own writes on it rest on.
fn seen(shown: &BTreeSet<String>, saw: &BTreeMap<String, BTreeSet<String>>) -> BTreeSet<String> {
    let beneath = |entry: &String| saw.get(entry).map(|saw| about(entry, saw));
    let beneath = shown.iter().filter_map(beneath).flatten();
    beneath.chain(shown.iter().cloned()).collect()
}

fn server_letter(gives: &Gives) -> &Posted {
    match gives {
        Gives::Server(posted) => posted,
        Gives::Device(_) => panic!("the server is given a letter"),
    }
}

type Desk = Office<Notes, Session, Asks<Notes>>;

fn post(office: &mut Desk, letter: &Posted, readings: &[&str]) -> Stored {
    let bea = Actor::new("bea").expect("an actor");
    let body = serde_json::json!({ "letter": letter, "needs": { "readings": readings, "holds": Holds::Everything } }).to_string();
    let answer = office.send(&bea, &body).expect("answers");
    prodrome_json::from_str(&answer).expect("reads")
}

fn speak(page: &mut Live<State>, office: &mut Desk, readings: &[&str]) {
    let answer = post(office, &letter(page), readings);
    page.step(Msg::Heard(Spoken::Other(
        SERVER.to_owned(),
        Heard::Took(Says::Server(answer)),
    )));
}

proptest! {
    /// Of the writes about the same thing, a write rests on those that the person saw, and on no other. Of the writes
    /// about other things it rests on none that the person did not see.
    #[test]
    fn a_write_rests_on_what_the_person_saw(steps in vec(step(), 1..14)) {
        let mut office = Office::<Notes>::open(&vocabulary(), writer(10, "ada"), "example.test", [])
            .expect("the genesis prints")
            .judging(no_bad as Asks<Notes>)
            .reading::<Notes>("notes");
        let frame = office.frame(&viewtree::replica::Needs::everything()).expect("frames");
        let open = || Page::open(&vocabulary(), writer(1, "bea"), &frame, &Device::Barred).expect("reads");
        let mut page = Live::<State>::start(StateReplica { store: open(), notes: Computes::server("notes") });

        let mut entries: BTreeMap<ObjectKey, String> = BTreeMap::new();
        let mut saw: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        let mut laptop = Page::open(&vocabulary(), writer(2, "bea"), &frame, &Device::Barred).expect("reads");
        // Everything that anybody wrote, also what the server refused.
        let mut whole = open();
        for (n, step) in steps.iter().enumerate() {
            match step {
                Step::Elsewhere(thing) => {
                    let name = office.write(&((*thing).to_owned(), format!("other {n}")), n as u64).expect("seals");
                    entries.insert(ObjectKey(name.to_hex()), format!("{thing} other {n}"));
                    whole.join(&server(), &Says::Server(office.frame(&viewtree::replica::Needs::everything()).expect("frames"))).expect("joins");
                }
                Step::Laptop(thing) => {
                    laptop.join(&server(), &Says::Server(office.frame(&viewtree::replica::Needs::everything()).expect("frames"))).expect("joins");
                    let before = <Notes as Folded<Notes>>::read(&laptop.read()).expect("reads");
                    let words = format!("laptop {n}");
                    let entry = format!("{thing} {words}");
                    saw.insert(entry, seen(&before, &saw));
                    let all = laptop.heads().expect("heads");
                    laptop.seal(&((*thing).to_owned(), words), n as u64, Over::Screen(&all)).expect("seals");
                    let letters = laptop.letters().expect("writes");
                    post(&mut office, server_letter(&letters[&server()]), &[]);
                    whole.join(&server(), &Says::Server(office.frame(&viewtree::replica::Needs::everything()).expect("frames"))).expect("joins");
                }
                Step::Press(writes) => {
                    let mut before = shown(&page);
                    let events: Vec<(String, String)> = writes.iter().enumerate().map(|(i, (thing, bad))| {
                        ((*thing).to_owned(), format!("{} {n}-{i}", if *bad { "bad" } else { "own" }))
                    }).collect();
                    for (thing, words) in &events {
                        let entry = format!("{thing} {words}");
                        saw.insert(entry.clone(), seen(&before, &saw));
                        before.insert(entry);
                    }
                    let press = events.into_iter().map(State::notes).fold(Update::none(), Update::then);
                    page.step(Msg::Write(press, n as u64));
                    prop_assert_eq!(shown(&page), before, "a write is shown at once");
                    let texts = Stored { letter: letter(&page), refused: BTreeMap::new(), values: BTreeMap::new(), before: BTreeSet::new() };
                    whole.join(&server(), &Says::Server(texts)).expect("joins");
                }
                Step::Speak { value } => {
                    let readings: &[&str] = if *value { &["notes"] } else { &[] };
                    speak(&mut page, &mut office, readings);
                }
            }
        }

        let own = whole.own().expect("reads");
        prop_assert_eq!(own.len(), saw.len());
        let named = |own: &Own<(String, String)>| (own.key.clone(), format!("{} {}", own.event.0, own.event.1));
        entries.extend(own.iter().map(named));
        for (key, entry) in own.iter().map(named) {
            let heads = BTreeMap::from([("store".to_owned(), vec![key.0.clone()])]);
            let mut past = whole.under(&heads, &entries.keys().cloned().collect()).expect("reads");
            past.remove(&key);
            let past: BTreeSet<String> = past.iter().filter_map(|name| entries.get(name).cloned()).collect();
            let saw = &saw[&entry];
            prop_assert!(past.is_subset(saw), "{} rests on {:?} over {:?}", entry, past, saw);
            prop_assert_eq!(about(&entry, &past), about(&entry, saw), "{}", entry);
        }
    }
}
