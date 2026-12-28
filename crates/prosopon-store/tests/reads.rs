//! A page that reads values and folds nothing. A holder of all the objects, at the heads that the page stands at, shows
//! what the page shows, and writes the same bytes as the page.

#![expect(
    dead_code,
    reason = "a struct of parts is never a value, and nobody writes to the count alone"
)]

mod support;

use std::collections::{BTreeMap, BTreeSet};

use prodrome::dag::Dag;
use prodrome::event::{Envelope, EventKind, Hash, TodoEvent, canonical, mk_completed, mk_created};
use prodrome::exchange::{Letter, Place, Report};
use prodrome::literal::Datetime;
use prodrome::reference::Todo;
use prodrome::schema::both::Both;
use prodrome::schema::side::Side;
use proptest::collection::vec;
use proptest::prelude::*;
use prosopon::{Device, letters};
use prosopon_store::objects::History;
use prosopon_store::office::{Asks, Office};
use prosopon_store::proof::{Session, Signed};
use prosopon_store::server::{Gives, Posted, SERVER, Says, Server, Stored, server};
use prosopon_store::shelf::{Folded, Recorded, Shelf};
use prosopon_store::tells::{Readings, Sent};
use prosopon_store::thread::Thread;
use support::{Kind, Of, Setting, Tab, keep_all, shelf, signature, vocabulary};
use viewtree::live::{Heard, Live, Msg, Spoken, Syncing};
use viewtree::replica::{Computes, Heads, Holds, Needs, Store as _, stands};
use viewtree::state::{Known, KnownPart, ObjectKey, Part, Said, Shared, Update, Writers};
use viewtree::{Answer, Parts};

/// What is done to a thing.
#[derive(Debug, Clone, PartialEq)]
enum Act {
    Open { words: String },
    Close,
}

type Done = (String, Act);

/// The things that are open, each with the words of the latest writes about it. There are more words than one where two
/// people wrote at the same time.
struct Open;

impl Part for Open {
    type Value = BTreeMap<String, BTreeSet<String>>;
    type Event = Done;
    type Key = String;
    const WRITERS: Writers = Writers::MultiValue;
    fn apply(value: &mut Self::Value, (thing, act): &Done) {
        match act {
            Act::Open { words } => {
                value.insert(thing.clone(), [words.clone()].into());
            }
            Act::Close => {
                value.remove(thing);
            }
        }
    }
    fn key((thing, _): &Done) -> String {
        thing.clone()
    }
    fn shows(value: &Self::Value, thing: &String) -> bool {
        value.contains_key(thing)
    }
}

/// How often a thing was opened.
struct Count;

impl Part for Count {
    type Value = usize;
    type Event = Done;
    type Key = ();
    const WRITERS: Writers = Writers::Commute;
    fn apply(value: &mut usize, (_, act): &Done) {
        *value += opens(act);
    }
    fn key(_: &Done) {}
    /// A count shows no thing.
    fn shows(_: &usize, (): &()) -> bool {
        false
    }
}

fn opens(act: &Act) -> usize {
    match act {
        Act::Open { .. } => 1,
        Act::Close => 0,
    }
}

impl Recorded for Open {
    type Kind = Kind;
    fn print((thing, act): &Done, at: Datetime, actor: &str) -> Result<String, String> {
        let made = match act {
            Act::Open { words } => mk_created::<Todo>(thing, at, actor, words, ""),
            Act::Close => mk_completed::<Todo>(thing, at, actor, ""),
        };
        let made = made.map_err(|e| e.to_string())?;
        Ok(canonical(
            &Both::<_, prodrome::definitions::Definitions>::of(Side::Left(made)),
        ))
    }
    fn event(recorded: &Kind) -> Option<Done> {
        let Side::Left(TodoEvent { kind, header, .. }) = recorded.side() else {
            return None;
        };
        let act = match kind {
            EventKind::Created { text, .. } => Act::Open {
                words: text.clone(),
            },
            EventKind::Completed { .. } => Act::Close,
            EventKind::Reopened { .. }
            | EventKind::Cancelled { .. }
            | EventKind::Tended { .. }
            | EventKind::SpecRevised { .. }
            | EventKind::EffectsRevised { .. }
            | EventKind::EntryRevised(_)
            | EventKind::Authored(_) => return None,
        };
        Some((header.todo.to_string(), act))
    }
}

impl<P: Setting> Folded<Open, P> for Open {
    fn read(history: &History<'_, Kind, P>) -> Result<Self::Value, String> {
        let mut things: BTreeMap<String, Vec<(Hash, Act)>> = BTreeMap::new();
        for (name, event) in P::events(history)? {
            if let Some((thing, act)) = Self::event(event) {
                things.entry(thing).or_default().push((name, act));
            }
        }
        let latest = |(thing, acts): (String, Vec<(Hash, Act)>)| {
            let beneath = acts.iter().flat_map(|(name, _)| {
                let mut under = history.dag().closure([*name]);
                under.remove(name);
                under
            });
            let beneath: BTreeSet<Hash> = beneath.collect();
            let words = acts.into_iter().filter_map(|(name, act)| match act {
                Act::Open { words } if !beneath.contains(&name) => Some(words),
                Act::Open { .. } | Act::Close => None,
            });
            let words: BTreeSet<String> = words.collect();
            (!words.is_empty()).then_some((thing, words))
        };
        Ok(things.into_iter().filter_map(latest).collect())
    }
}

impl<P: Setting> Folded<Open, P> for Count {
    fn read(history: &History<'_, Kind, P>) -> Result<usize, String> {
        let events = P::events(history)?.into_iter();
        let events = events.filter_map(|(_, event)| Open::event(event));
        Ok(events.map(|(_, act)| opens(&act)).sum())
    }
}

type Store<P> = Shelf<Open, P, Server>;

/// The pages of a world.
trait Pages: Setting {
    type State: Shared<Store = Store<Self>>;
    /// One that reads both values from its server.
    fn reads(store: Store<Self>) -> Live<Self::State>;
    /// One that folds them.
    fn folds(store: Store<Self>) -> Live<Self::State>;
    fn write(done: Done) -> Update<Self::State>;
    fn parts(known: &Known<Self::State>) -> (&KnownPart<Open>, &KnownPart<Count>);
}

macro_rules! pages {
    ($state:ident, $replica:ident, $proves:ty) => {
        #[derive(Parts)]
        #[store(Store<$proves>)]
        struct $state {
            #[place(shared = "store")]
            open: Open,
            #[place(shared = "store")]
            count: Count,
        }

        impl Pages for $proves {
            type State = $state;
            fn reads(store: Store<Self>) -> Live<$state> {
                Live::start($replica {
                    store,
                    open: Computes::server("open"),
                    count: Computes::server("count"),
                })
            }
            fn folds(store: Store<Self>) -> Live<$state> {
                Live::start($replica {
                    store,
                    open: Computes::tab(),
                    count: Computes::tab(),
                })
            }
            fn write(done: Done) -> Update<$state> {
                $state::open(done)
            }
            fn parts(known: &Known<$state>) -> (&KnownPart<Open>, &KnownPart<Count>) {
                (&known.open, &known.count)
            }
        }
    };
}
pages!(Read, ReadReplica, Session);
pages!(ReadSigned, ReadSignedReplica, Signed);

#[derive(Debug, Clone)]
enum Step {
    /// The person does this in the page. They close only what they see open.
    Press(&'static str, bool),
    /// The laptop takes what the server has.
    Meet,
    /// The person does this on the laptop, over what it has, and the server takes it.
    Laptop(&'static str, bool),
    /// The device signs what the page gave it to sign.
    Sign,
    /// The page speaks with its holder, and hears the answer or loses it.
    Speak(bool),
    /// The thread, where there is one, speaks with the server.
    Between,
    Reload,
    Copy,
    /// The server comes back from the last copy.
    Backup,
}

fn thing() -> impl Strategy<Value = &'static str> {
    prop::sample::select(vec!["eggs", "milk", "salt"])
}

fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        4 => (thing(), any::<bool>()).prop_map(|(thing, closes)| Step::Press(thing, closes)),
        3 => Just(Step::Meet),
        5 => (thing(), any::<bool>()).prop_map(|(thing, closes)| Step::Laptop(thing, closes)),
        3 => Just(Step::Sign),
        6 => prop::bool::weighted(0.8).prop_map(Step::Speak),
        3 => Just(Step::Between),
        1 => Just(Step::Reload),
        1 => Just(Step::Copy),
        1 => Just(Step::Backup),
    ]
}

/// The server refuses each write that ends so.
fn no_seven(event: &Kind) -> Option<String> {
    match Open::event(event) {
        Some((_, Act::Open { words })) if words.ends_with('7') => Some("No seven.".to_owned()),
        Some(_) | None => None,
    }
}

/// What the server has when the world begins.
#[derive(Debug, Clone, Copy)]
enum Old {
    New,
    /// So many things that were opened and closed that the store wrote a snapshot of them, if it writes any.
    Long,
}

impl Old {
    fn office<P: Setting>(self, run: u8) -> Office<Open, P> {
        let mut office = office(run);
        let things = match self {
            Self::New => 0..0,
            Self::Long => 0..20,
        };
        for thing in things {
            let words = "old".to_owned();
            for act in [Act::Open { words }, Act::Close] {
                let done = (format!("old-{thing}"), act);
                office.write(&done, 0).expect("writes");
            }
        }
        office
    }
}

fn office<P: Setting>(run: u8) -> Office<Open, P> {
    let office = P::office::<Open>(run).judging(no_seven as Asks<Open>);
    office.reading::<Open>("open").reading::<Count>("count")
}

struct World<P: Pages> {
    office: Office<Open, P>,
    copy: Office<Open, P>,
    thread: Option<Thread<Open, P>>,
    page: Live<P::State>,
    laptop: Live<P::State>,
    device: Device,
    /// Every object that was ever written.
    all: BTreeSet<String>,
    runs: u8,
    ms: u64,
}

fn answer(sent: &Gives, needs: &Needs, mut answers: impl FnMut(&str) -> Stored) -> Stored {
    let Gives::Server(letter) = sent else {
        panic!("the server is given a letter");
    };
    answers(&serde_json::json!({ "letter": letter, "needs": needs }).to_string())
}

fn sends<P: Setting>(office: &mut Office<Open, P>, body: &str) -> Stored {
    let answer = office.send(&P::sender(), body).expect("answers");
    prodrome_json::from_str(&answer).expect("reads")
}

impl<P: Pages> World<P> {
    fn new(threaded: bool, old: Old) -> Self {
        let device = Device::Lasting { things: Vec::new() };
        let readings = Readings::default().reading::<Open>("open");
        let readings = readings.reading::<Count>("count");
        let office = old.office(100);
        Self {
            copy: office.clone(),
            office,
            thread: threaded.then(|| Thread::new(shelf(1, Of::Here, &device), readings)),
            page: P::reads(shelf(2, Of::Here, &device)),
            laptop: P::folds(shelf(3, Of::Elsewhere, &Device::Barred)),
            device,
            all: BTreeSet::new(),
            runs: 3,
            // Later than each write of the old store, whose instants a page that reads does not know.
            ms: 100,
        }
    }

    fn fresh(&mut self) -> u8 {
        self.runs += 1;
        self.runs
    }

    fn act(&mut self, thing: &str, closes: bool) -> Done {
        self.ms += 1;
        let act = if closes {
            Act::Close
        } else {
            Act::Open {
                words: format!("words {}", self.ms),
            }
        };
        (thing.to_owned(), act)
    }

    fn keep_all(&mut self) {
        let mut tabs: Vec<&mut dyn Tab> = vec![&mut self.page];
        tabs.extend(self.thread.as_mut().map(|thread| thread as &mut dyn Tab));
        keep_all(&mut self.device, &mut tabs);
        // What the page wrote and nobody signed yet is on no device. A copy of the page signs it here.
        let mut signed = Device::Lasting { things: Vec::new() };
        let mut page = self.page.clone();
        if let Some(signature) = signature::<P>(Of::Here, &page) {
            page.hears(signature);
            keep_all(&mut signed, &mut [&mut page]);
        }
        let texts = self.device.things().iter().chain(signed.things());
        let texts = texts.map(|thing| thing.text().expect("a text").to_owned());
        self.all.extend(texts.chain(self.office.record().prints));
    }

    fn parts(&self) -> (&KnownPart<Open>, &KnownPart<Count>) {
        parts::<P>(&self.page)
    }

    fn all(&self) -> Dag<Kind> {
        Dag::from_texts(&vocabulary(), self.all.iter().map(String::as_str))
    }

    /// A holder of every object that `names` rest on, with them, and of the writes `own` with their proofs.
    fn holder(&self, names: impl IntoIterator<Item = Hash>, own: &BTreeSet<Hash>) -> Store<P> {
        let all = self.all();
        let key = |name: &Hash| matches!(all.get(name), Some(Envelope::KeyAdded(_)));
        let proves = |object: &Envelope<Kind>| {
            matches!(object, Envelope::Signed(signed)
                if own.contains(&signed.object) || key(&signed.object))
        };
        let signs = all.objects().iter().filter(|(_, object)| proves(object));
        let signs = signs.map(|(name, _)| *name);
        let names = all.closure(names.into_iter().chain(signs).chain(own.iter().copied()));
        let print = |name: &Hash| {
            let print = all.print(name).expect("it was written");
            String::from_utf8(print).expect("a text")
        };
        let letter = Letter {
            report: Report::Begin {
                place: Place {
                    run: Hash::of_bytes(b"all"),
                    at: 1,
                },
                heard: BTreeMap::new(),
                both: BTreeSet::new(),
                more: names.clone(),
            },
            prints: names.iter().map(print).collect(),
        };
        let mut holder = shelf(200, Of::Here, &Device::Barred);
        let says = Says::Server(Stored {
            letter: Posted(letter),
            refused: BTreeMap::new(),
            values: BTreeMap::new(),
            before: BTreeSet::new(),
        });
        holder.join(&server(), &says).expect("joins");
        holder
    }

    /// What `F` is at the heads where the page has it, with those of `own` that these do not cover.
    fn means<F: Folded<Open, P>>(&self, own: &[Hash], part: &KnownPart<F>) -> Option<F::Value> {
        let all = self.all();
        let covered = all.closure(hashes(part.at.as_ref()?));
        // A page that folds counts a write of its own before there is a proof of it.
        let mine = own.iter().filter(|name| covered.contains(name));
        let holder = self.holder(hashes(part.at.as_ref()?), &mine.copied().collect());
        let mut value = F::read(&holder.read()).expect("reads");
        for name in own.iter().filter(|name| !covered.contains(name)) {
            let event = all.get(name).and_then(Envelope::event);
            F::apply(&mut value, &event.and_then(Open::event).expect("a write"));
        }
        Some(value)
    }

    fn agrees(&self, page: &Live<P::State>) -> Result<(), TestCaseError> {
        let ((open, count), own) = (parts::<P>(page), own::<P>(page));
        if let Some(value) = self.means(&own, open) {
            prop_assert_eq!(&open.value, &value);
        }
        if let Some(value) = self.means(&own, count) {
            prop_assert_eq!(count.value, value);
        }
        Ok(())
    }

    fn press(&mut self, thing: &str, closes: bool) -> Result<(), TestCaseError> {
        let (open, count) = self.parts();
        if closes && !open.value.contains_key(thing) {
            return Ok(());
        }
        let mut saw = Heads::new();
        for at in [&open.at, &count.at] {
            stands(&mut saw, at.as_ref());
        }
        // The page says nothing of what the person did not see: it does not know that there is something.
        let at = open.at.iter().flat_map(hashes);
        let seen = Open::read(&self.holder(at, &BTreeSet::new()).read()).expect("reads");
        let done = self.act(thing, closes);
        let before = own::<P>(&self.page);
        let mut whole = self.holder(hashes(&saw), &before.iter().copied().collect());
        let named = hash(&whole.seal(&done, self.ms, &saw).expect("seals"));
        self.page.step(Msg::Write(P::write(done), self.ms));
        let mut new = own::<P>(&self.page);
        new.retain(|name| !before.contains(name));
        prop_assert_eq!(new.len(), 1);
        prop_assert!(
            !seen.contains_key(thing) || new == [named],
            "{} is not written over what the person saw",
            thing
        );
        Ok(())
    }

    fn laptop(&mut self, thing: &str, closes: bool) {
        let open = &P::parts(self.laptop.known().expect("runs")).0.value;
        if closes && !open.contains_key(thing) {
            return;
        }
        let done = self.act(thing, closes);
        self.laptop.step(Msg::Write(P::write(done), self.ms));
        if let Some(signed) = signature::<P>(Of::Elsewhere, &self.laptop) {
            self.laptop.hears(signed);
        }
        self.meet();
    }

    fn meet(&mut self) {
        let says = self.laptop.says(&server());
        if let Some(Syncing::Send { letter, needs }) = says {
            let stored = answer(&letter, &needs, |body| sends(&mut self.office, body));
            self.laptop.hears(from_server(Some(stored)));
        }
    }

    fn sign(&mut self) {
        if let Some(signed) = signature::<P>(Of::Here, &self.page) {
            self.page.hears(signed);
        }
    }

    fn speak(&mut self, hears: bool) {
        let online = || Spoken::Other(SERVER.to_owned(), Heard::Online);
        self.page.hears(online());
        let Some(Syncing::Send { letter, needs }) = self.page.says(&server()) else {
            return;
        };
        let stored = match &mut self.thread {
            None => answer(&letter, &needs, |body| sends(&mut self.office, body)),
            Some(thread) => {
                let number = letters::Letter(1);
                let mut stored = None;
                let sent = |body: &str| Sent::read(body.as_bytes()).expect("a send");
                let Gives::Server(posted) = &letter else {
                    panic!("the server is given a letter");
                };
                let body = serde_json::json!({ "letter": posted, "needs": needs });
                thread.asked(number, sent(&body.to_string()));
                for answered in thread.answers() {
                    match answered.answer {
                        Answer::Done { body } => stored = Some(body),
                        Answer::Unreached => panic!("nothing keeps the server from the thread"),
                        Answer::Refused { words, .. } => panic!("{words}"),
                    }
                }
                thread.let_go(number);
                // The thread answers when there is something to say, and until then the page waits.
                let Some(stored) = stored else {
                    return;
                };
                stored
            }
        };
        self.page.hears(from_server(hears.then_some(stored)));
    }

    fn between(&mut self) {
        let Some(thread) = &mut self.thread else {
            return;
        };
        if let Some(Syncing::Send { letter, needs }) = thread.says(&server()) {
            let stored = answer(&letter, &needs, |body| sends(&mut self.office, body));
            thread.hears(from_server(Some(stored)));
        }
    }

    fn take(&mut self, step: &Step) -> Result<(), TestCaseError> {
        match step {
            Step::Press(thing, closes) => self.press(thing, *closes)?,
            Step::Meet => self.meet(),
            Step::Laptop(thing, closes) => self.laptop(thing, *closes),
            Step::Sign => self.sign(),
            Step::Speak(hears) => self.speak(*hears),
            Step::Between => self.between(),
            Step::Reload => {
                let run = self.fresh();
                self.page = P::reads(shelf(run, Of::Here, &self.device));
            }
            Step::Copy => self.copy = self.office.clone(),
            Step::Backup => {
                let run = self.fresh();
                self.office = office(100 + run);
                self.office.restore(&self.copy.record()).expect("reads");
            }
        }
        self.keep_all();
        self.agrees(&self.page)?;
        // A page that folds, opened with no network on the device that this page keeps on.
        self.agrees(&P::folds(shelf(201, Of::Here, &self.device)))
    }
}

fn parts<P: Pages>(page: &Live<P::State>) -> (&KnownPart<Open>, &KnownPart<Count>) {
    P::parts(page.known().expect("the page runs"))
}

/// The person's writes that nobody refused, as the page knows them, in the order they were made in.
fn own<P: Pages>(page: &Live<P::State>) -> Vec<Hash> {
    let own = parts::<P>(page).0.own.values().flatten();
    let own = own
        .filter(|(_, written)| !matches!(written.standing.others[SERVER], Said::Refused { .. }));
    let mut own: Vec<(u64, Hash)> = own.map(|(key, own)| (own.at, hash(key))).collect();
    own.sort_unstable();
    own.into_iter().map(|(_, name)| name).collect()
}

fn from_server(stored: Option<Stored>) -> Spoken<Says> {
    let heard = stored.map_or(Heard::Unreached, |stored| Heard::Took(Says::Server(stored)));
    Spoken::Other(SERVER.to_owned(), heard)
}

fn hash(key: &ObjectKey) -> Hash {
    Hash::new(&key.0).expect("a name")
}

fn hashes(heads: &Heads) -> impl Iterator<Item = Hash> + '_ {
    let names = heads.values().flatten();
    names.map(|name| Hash::new(name).expect("a name"))
}

/// At every moment the page shows what a holder of all the objects shows at the same heads, and a write over something
/// that it shows has the name that this holder gives it. After all that the page asks for nothing more, it shows what
/// the server reads, and the server has every write of the page that it did not refuse, also one that a copy lost.
fn plays<P: Pages>(threaded: bool, old: Old, steps: &[Step]) -> Result<(), TestCaseError> {
    let mut world = World::<P>::new(threaded, old);
    for step in steps {
        world.take(step)?;
    }
    for round in 0.. {
        prop_assert!(round < 12, "the page and its holder talk without an end");
        let before = world.parts().0.clone();
        for step in [
            Step::Sign,
            Step::Between,
            Step::Speak(true),
            Step::Between,
            Step::Speak(true),
        ] {
            world.take(&step)?;
        }
        if round > 0 && before == *world.parts().0 {
            break;
        }
    }
    let there = world.office.read::<Open>().expect("reads");
    let (open, count) = world.parts();
    prop_assert_eq!(&open.value, &there);
    prop_assert_eq!(count.value, world.office.read::<Count>().expect("reads"));
    let asks = world.page.says(&server());
    prop_assert!(
        matches!(asks, Some(Syncing::Send { needs, .. }) if needs.readings.is_empty()),
        "it asks for a value that it has: {:?}",
        world.page.says(&server())
    );
    for (name, written) in open.own.values().flatten() {
        let said = &written.standing.others[SERVER];
        prop_assert!(
            matches!(said, Said::Has | Said::Refused { .. }),
            "{:?} {:?}",
            name,
            said
        );
    }
    Ok(())
}

fn old() -> impl Strategy<Value = Old> {
    prop::sample::select(vec![Old::New, Old::Long])
}

/// The things that an answer brings objects about, and how many objects it brings about none.
fn brings<P: Setting>(office: &Office<Open, P>, answer: &Stored) -> (BTreeSet<String>, usize) {
    let all = Dag::<Kind>::from_texts(
        &vocabulary(),
        office.record().prints.iter().map(String::as_str),
    );
    let (mut things, mut others) = (BTreeSet::new(), 0);
    for print in &answer.letter.0.prints {
        let object = match all.get(&Hash::of_bytes(print.as_bytes())) {
            Some(Envelope::Signed(signed)) => all.get(&signed.object),
            object => object,
        };
        match object.and_then(Envelope::event).and_then(Open::event) {
            Some((thing, _)) => _ = things.insert(thing),
            None => others += 1,
        }
    }
    (things, others)
}

/// An answer brings the writes about what its value shows and about what is new to the page, and no others.
fn brings_what_is_shown<P: Setting>() {
    let mut office = Old::Long.office::<P>(100);
    let empty = office.frame(&Needs::default()).expect("frames");
    let (things, keys) = brings(&office, &empty);
    assert_eq!(things, BTreeSet::new());
    let open = |thing: &str| {
        let words = "open".to_owned();
        (thing.to_owned(), Act::Open { words })
    };
    let names = |things: &[&str]| things.iter().map(|&thing| thing.to_owned()).collect();
    office.write(&open("eggs"), 1).expect("writes");
    let reads = |reading: &str| Needs {
        readings: vec![reading.to_owned()],
        holds: Holds::Shown,
    };
    let counted = office.frame(&reads("count")).expect("frames");
    assert_eq!(brings(&office, &counted), (BTreeSet::new(), keys));
    let shown = office.frame(&reads("open")).expect("frames");
    assert_eq!(brings(&office, &shown), (names(&["eggs"]), keys));

    let mut page = shelf::<Open, P>(1, Of::Here, &Device::Barred);
    page.join(&server(), &Says::Server(counted)).expect("joins");
    office.write(&open("old-3"), 2).expect("writes");
    let news = asks(&mut office, &page).1;
    assert_eq!(brings(&office, &news).0, names(&["old-3"]));
    }

/// What the page gives the server, and what it is told for it.
fn asks<P: Setting>(office: &mut Office<Open, P>, page: &Store<P>) -> (Letter, Stored) {
    let Gives::Server(letter) = page.letters().expect("writes")[&server()].clone() else {
        panic!("the server is given a letter");
    };
    let body = serde_json::json!({ "letter": letter, "needs": Needs::default() }).to_string();
    (letter.0, sends(office, &body))
}

/// A page that holds a part of a long store gives its write once, and never a name of what it does not hold.
#[test]
fn a_page_gives_its_write_once() {
    let mut office = Old::Long.office::<Session>(100);
    let first = office.frame(&Needs::default()).expect("frames");
    let mut page = shelf::<Open, Session>(1, Of::Here, &Device::Barred);
    page.join(&server(), &Says::Server(first)).expect("joins");
    let open = Act::Open {
        words: "open".to_owned(),
    };
    page.seal(&("eggs".to_owned(), open), 100, &Heads::new())
        .expect("seals");
    let mut gives = |page: &mut Store<Session>| {
        let (letter, told) = asks(&mut office, page);
        page.join(&server(), &Says::Server(told)).expect("joins");
        let (Report::Begin { both, more, .. } | Report::Answer { both, more, .. }) = letter.report;
        assert!(both.len() + more.len() < 4, "{both:?} {more:?}");
        letter.prints.len()
    };
    assert_eq!([gives(&mut page), gives(&mut page)], [1, 0]);
}

#[test]
fn an_answer_brings_what_is_shown_and_what_is_new() {
    brings_what_is_shown::<Session>();
    brings_what_is_shown::<Signed>();
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]

    #[test]
    fn a_page_that_reads_is_as_one_that_holds_all(threaded in any::<bool>(), old in old(), steps in vec(step(), 1..24)) {
        plays::<Session>(threaded, old, &steps)?;
    }

    #[test]
    fn a_page_that_reads_signs_as_one_that_holds_all(threaded in any::<bool>(), old in old(), steps in vec(step(), 1..24)) {
        plays::<Signed>(threaded, old, &steps)?;
    }
}
