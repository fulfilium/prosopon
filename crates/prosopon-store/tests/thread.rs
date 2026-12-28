//! Several pages read one store over a thread, which has its own lines to the device and to the server.

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};

use prodrome::composed::{self, Composed};
use prodrome::dag::Dag;
use prodrome::event::{
    Actor, Envelope, EventKind, Hash, TodoEvent, canonical, canonical_envelope, mk_created,
};
use prodrome::literal::Datetime;
use prodrome::reference::Todo;
use prodrome::schema::Schema;
use prodrome::schema::both::Both;
use prodrome::schema::side::Side;
use prodrome::sign::{PublicKey, Secret, mk_key_revoked};
use proptest::collection::vec;
use proptest::prelude::*;
use prosopon::letters::{Answered, Letter};
use prosopon::{Device, Given, Line, Thing, Unsigned};
use prosopon_store::objects::History;
use prosopon_store::office::{Asks, Office};
use prosopon_store::proof::{Keys, Proves, Session, Signed, Writer, signed, signed_by};
use prosopon_store::run::Run;
use prosopon_store::server::{Gives, SERVER, Says, Server, Stored, genesis};
use prosopon_store::shelf::{Folded, Recorded, Shelf};
use prosopon_store::tells::{Readings, Sent};
use prosopon_store::thread::Thread;
use viewtree::live::{Heard, Live, Msg, Reach, Slot, Source, Spoken, Syncing, Telling};
use viewtree::replica::{Computes, Store};
use viewtree::state::{Holder, Known, KnownPart, Part, Said, Shared, Writers};
use viewtree::{Answer, Parts};

type Kind = Composed<Todo>;

thread_local! {
    /// How many events the reading of the titles was given, by a fold of a store or one after another.
    static GIVEN: Cell<usize> = const { Cell::new(0) };
}

fn given(events: usize) {
    GIVEN.set(GIVEN.get() + events);
}

/// The titles of the todos made.
struct Titles;

impl Part for Titles {
    type Value = BTreeSet<String>;
    type Event = String;
    type Key = String;
    const WRITERS: Writers = Writers::Commute;
    fn apply(value: &mut Self::Value, event: &String) {
        given(1);
        value.insert(event.clone());
    }
    fn key(event: &String) -> String {
        event.clone()
    }
}

impl Recorded for Titles {
    type Kind = Kind;
    fn print(event: &String, at: Datetime, actor: &str) -> Result<String, String> {
        let made = mk_created::<Todo>(event, at, actor, event, "").map_err(|e| e.to_string())?;
        Ok(canonical(
            &Both::<_, prodrome::definitions::Definitions>::of(Side::Left(made)),
        ))
    }
    fn event(recorded: &Kind) -> Option<String> {
        match recorded.side() {
            Side::Left(TodoEvent {
                kind: EventKind::Created { text, .. },
                ..
            }) => Some(text.clone()),
            Side::Left(_) | Side::Right(_) => None,
        }
    }
}

impl<P: Setting> Folded<Titles, P> for Titles {
    fn read(history: &History<'_, Kind, P>) -> Result<BTreeSet<String>, String> {
        let events = P::events(history)?;
        given(events.len());
        Ok(events.into_iter().filter_map(Self::event).collect())
    }
}

/// A device of Ada's.
#[derive(Clone, Copy)]
enum Of {
    /// The one with the pages and the thread.
    Here,
    /// One that writes once and is seen no more.
    Elsewhere,
}

/// Who proves the writes of a world.
trait Setting: Proves {
    /// What a page of it knows.
    type Pantry: Shared<Store = Shelf<Titles, Self, Server>>;
    /// The events that a fold counts.
    fn events<'a>(history: &History<'a, Kind, Self>) -> Result<Vec<&'a Kind>, String>;
    fn page(store: Shelf<Titles, Self, Server>) -> Live<Self::Pantry>;
    fn write(title: String) -> Msg<Self::Pantry>;
    fn titles(known: &Known<Self::Pantry>) -> &KnownPart<Titles>;
    fn writer(run: u8, of: Of) -> Writer<Self::Key>;
    fn office(run: u8) -> Office<Titles, Self>;
    fn sender() -> Self::Sender;
    /// What the device gives back for `unsigned`.
    fn signature_by(of: Of, unsigned: &Unsigned) -> Thing;
    /// What says over all that `office` has that the key of [`Of::Here`] signs no more. There is none without keys.
    fn revoked(office: &Office<Titles, Self>) -> Vec<String>;
}

macro_rules! pantry {
    ($pantry:ident, $replica:ident, $proves:ty) => {
        #[derive(Parts)]
        #[expect(dead_code, reason = "it names the parts and is never a value")]
        #[store(Shelf<Titles, $proves, Server>)]
        struct $pantry {
            #[place(shared = "titles")]
            titles: Titles,
        }
    };
}
pantry!(Pantry, PantryReplica, Session);
pantry!(Locked, LockedReplica, Signed);

impl Setting for Session {
    type Pantry = Pantry;
    fn events<'a>(history: &History<'a, Kind, Self>) -> Result<Vec<&'a Kind>, String> {
        Ok(history.events()?.collect())
    }
    fn page(store: Shelf<Titles, Self, Server>) -> Live<Pantry> {
        Live::start(PantryReplica {
            store,
            titles: Computes::server("titles"),
        })
    }
    fn write(title: String) -> Msg<Pantry> {
        Msg::Write(Pantry::titles(title), 5)
    }
    fn titles(known: &Known<Pantry>) -> &KnownPart<Titles> {
        &known.titles
    }
    fn writer(run: u8, _: Of) -> Writer<()> {
        Writer::session(Run::from([run; 32]), "ada", 0).expect("an actor")
    }
    fn office(run: u8) -> Office<Titles> {
        Office::open(&vocabulary(), Self::writer(run, Of::Here), STORE, []).expect("opens")
    }
    fn sender() -> Actor {
        ada()
    }
    fn signature_by(_: Of, unsigned: &Unsigned) -> Thing {
        panic!("nobody signs {unsigned:?}")
    }
    fn revoked(_: &Office<Titles>) -> Vec<String> {
        Vec::new()
    }
}

/// The office has the root key.
fn root() -> Secret {
    Secret::new(&"a".repeat(64)).expect("a seed")
}

fn secret(of: Of) -> Secret {
    let seed = match of {
        Of::Here => "b",
        Of::Elsewhere => "c",
    };
    Secret::new(&seed.repeat(64)).expect("a seed")
}

/// Each reads what its own key says and what the office says.
fn keys(key: PublicKey) -> Keys {
    Keys {
        root: key.clone(),
        key,
        roots: [root().public()].into(),
    }
}

impl Setting for Signed {
    type Pantry = Locked;
    fn events<'a>(history: &History<'a, Kind, Self>) -> Result<Vec<&'a Kind>, String> {
        let by = |root| history.by(root).map_err(|e| e.to_string());
        let proven = history.roots().map(by).collect::<Result<Vec<_>, _>>()?;
        let events: BTreeMap<_, _> = proven
            .into_iter()
            .flatten()
            .map(|write| (write.name, write.event))
            .collect();
        Ok(events.into_values().collect())
    }
    fn page(store: Shelf<Titles, Self, Server>) -> Live<Locked> {
        Live::start(LockedReplica {
            store,
            titles: Computes::server("titles"),
        })
    }
    fn write(title: String) -> Msg<Locked> {
        Msg::Write(Locked::titles(title), 5)
    }
    fn titles(known: &Known<Locked>) -> &KnownPart<Titles> {
        &known.titles
    }
    fn writer(run: u8, of: Of) -> Writer<Keys> {
        Writer {
            run: Run::from([run; 32]),
            actor: ada(),
            key: keys(secret(of).public()),
            epoch: 0,
        }
    }
    fn office(run: u8) -> Office<Titles, Self> {
        let writer = Writer {
            run: Run::from([run; 32]),
            actor: Actor::new("office").expect("an actor"),
            key: Keys {
                key: root(),
                root: root().public(),
                roots: BTreeSet::new(),
            },
            epoch: 0,
        };
        let mut office = Office::open(&vocabulary(), writer, STORE, []).expect("opens");
        for of in [Of::Here, Of::Elsewhere] {
            office.admit(&ada(), &secret(of).public());
        }
        office
    }
    fn sender() {}
    fn signature_by(of: Of, unsigned: &Unsigned) -> Thing {
        signed(unsigned, &secret(of)).expect("a store asks for it")
    }
    fn revoked(office: &Office<Titles, Self>) -> Vec<String> {
        let has = Dag::<Kind>::from_texts(&vocabulary(), office.record().prints);
        let genesis = *has.geneses().first().expect("begins");
        let past = has.tips().into_iter().collect();
        let key = secret(Of::Here).public();
        let revoked = mk_key_revoked(genesis, past, ada(), key).expect("tips");
        let revoked = signed_by::<Kind>(&root(), vec![Envelope::KeyRevoked(revoked)]);
        revoked.iter().map(canonical_envelope).collect()
    }
}

const STORE: &str = "example.test";

fn vocabulary() -> <Kind as Schema>::Vocabulary {
    composed::vocabulary::<Todo>().expect("admits")
}

fn ada() -> Actor {
    Actor::new("ada").expect("an actor")
}

fn no_bread(event: &Kind) -> Option<String> {
    match Both::side(event) {
        Side::Left(TodoEvent {
            kind: EventKind::Created { text, .. },
            ..
        }) if text.starts_with("bread") => Some("No bread.".to_owned()),
        _ => None,
    }
}

fn begins() -> Stored {
    genesis::<Titles>(STORE).expect("begins")
}

fn begun<P: Setting>(run: u8) -> Office<Titles, P> {
    P::office(run).judging(no_bread as Asks<Titles>)
}

/// The office that has this run, and `record`.
fn office<P: Setting>(run: u8, record: &Office<Titles, P>) -> Office<Titles, P> {
    let mut office = begun(run);
    office.restore(&record.record()).expect("the record reads");
    office
}

/// What a page shows: the titles, once it knows them, and where each own write stands with the server.
type Shown = (Option<BTreeSet<String>>, Vec<(String, Said)>);

struct Page<P: Setting> {
    live: Live<P::Pantry>,
    /// The letter that the thread was asked last, until it is answered.
    asked: Option<(Letter, Syncing<Gives>)>,
}

#[derive(Debug, Clone)]
enum Step {
    Write(usize, &'static str),
    Elsewhere,
    Network(bool),
    /// The page posts what it says now to the thread, in the place of the letter it posted before.
    Post(usize),
    /// The device signs what the thread, or a page after it, gave it to sign.
    Sign(usize),
    /// Somebody says at the server that the key of this device signs no more.
    Revoke,
    /// What the thread says now goes to the server, or is lost.
    Send,
    /// What the server said to that comes to the thread.
    Hear,
    /// The thread answers the letters that it can answer.
    Answer,
    /// Everything that can be said is said.
    Talk,
    Reload(usize),
    /// The browser stopped the thread. The next one knows what the device kept.
    Restart,
    Copy,
    /// The server comes back from the last copy.
    Backup,
}

fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        4 => (0..2_usize, prop::sample::select(vec!["bread", "eggs", "tea"])).prop_map(|(page, title)| Step::Write(page, title)),
        1 => Just(Step::Elsewhere),
        2 => any::<bool>().prop_map(Step::Network),
        3 => (0..2_usize).prop_map(Step::Post),
        3 => (0..3_usize).prop_map(Step::Sign),
        2 => Just(Step::Revoke),
        3 => Just(Step::Send),
        3 => Just(Step::Hear),
        3 => Just(Step::Answer),
        6 => Just(Step::Talk),
        1 => (0..2_usize).prop_map(Step::Reload),
        1 => Just(Step::Restart),
        1 => Just(Step::Copy),
        1 => Just(Step::Backup),
    ]
}

struct World<P: Setting> {
    office: Office<Titles, P>,
    copy: Office<Titles, P>,
    /// Every name that an office ever had.
    had: BTreeSet<String>,
    /// What an office had when the key was revoked.
    stood: BTreeSet<String>,
    /// Whether an office went back to a copy with less than it had.
    forgot: bool,
    device: Device,
    network: bool,
    thread: Thread<Titles, P>,
    /// What the thread sent last, and what comes back.
    on_the_way: Option<(Gives, Heard<Says, String>)>,
    pages: Vec<Page<P>>,
    /// Whether the thread can know what the server has: the server told it, or told one before it that the device kept from.
    told: bool,
    count: u8,
    letters: u32,
}

fn thread<P: Setting>(run: u8, device: &Device) -> Thread<Titles, P> {
    let readings = Readings::default().reading::<Titles>("titles");
    Thread::new(shelf(run, Of::Here, device), readings)
}

fn shelf<P: Setting>(run: u8, of: Of, device: &Device) -> Shelf<Titles, P, Server> {
    Shelf::open(&vocabulary(), P::writer(run, of), &begins(), device).expect("opens")
}

fn page<P: Setting>(run: u8, of: Of, device: &Device) -> Page<P> {
    Page {
        live: P::page(shelf(run, of, device)),
        asked: None,
    }
}

/// What the device says once it signed what `ask` gives it to sign, if that is anything.
fn signs<P: Setting>(of: Of, ask: Option<Syncing<Gives>>) -> Option<Spoken<Says>> {
    let Some(Syncing::Send {
        letter: Gives::Device(given),
        ..
    }) = ask
    else {
        return None;
    };
    let things = given.iter().filter_map(|given| match given {
        Given::Unsigned(unsigned) => Some(P::signature_by(of, unsigned)),
        Given::Root(_) | Given::Replace { .. } => None,
    });
    let things: Vec<Thing> = things.collect();
    (!things.is_empty()).then_some(Spoken::Device(Heard::Took(Says::Device(Line::Signed {
        things,
    }))))
}

fn keeps(given: &[Given]) -> Vec<Thing> {
    let things = given.iter().filter_map(|given| match given {
        Given::Root(root) => Some(root.thing.clone()),
        Given::Unsigned(_) | Given::Replace { .. } => None,
    });
    things.collect()
}

impl<P: Setting> World<P> {
    fn new(device: Device) -> Self {
        Self {
            office: begun(100),
            copy: begun(100),
            had: BTreeSet::new(),
            stood: BTreeSet::new(),
            forgot: false,
            network: true,
            thread: thread(1, &device),
            on_the_way: None,
            pages: vec![page(2, Of::Here, &device), page(3, Of::Here, &device)],
            device,
            told: false,
            count: 3,
            letters: 0,
        }
    }

    fn fresh(&mut self) -> u8 {
        self.count += 1;
        self.count
    }

    fn take(&mut self, step: &Step) {
        match step {
            Step::Write(at, title) => {
                let n = self.fresh();
                self.pages[*at].live.step(P::write(format!("{title}-{n}")));
                // The device has a write before the person can do anything else.
                self.keep_all();
            }
            Step::Elsewhere => {
                let run = self.fresh();
                let mut other = page::<P>(run, Of::Elsewhere, &Device::Barred);
                other.live.step(P::write(format!("salt-{run}")));
                if let Some(signed) = signs::<P>(Of::Elsewhere, says(&other.live, &Holder::Device))
                {
                    other.live.step(Msg::Heard(signed));
                }
                let Some(Syncing::Send {
                    letter: Gives::Server(letter),
                    ..
                }) = says(&other.live, &server())
                else {
                    panic!("a page with a write sends it");
                };
                self.office
                    .receive(&P::sender(), letter.0.prints)
                    .expect("takes");
            }
            Step::Network(up) => {
                self.network = *up;
                if *up {
                    self.wakes();
                }
            }
            Step::Post(at) => self.post(*at),
            Step::Sign(at) => self.sign(*at),
            Step::Revoke => {
                let revoked = P::revoked(&self.office);
                if !revoked.is_empty() {
                    self.stood
                        .extend(self.office.read::<Titles>().expect("reads"));
                    self.office.receive(&P::sender(), revoked).expect("takes");
                }
            }
            Step::Send => self.send(),
            Step::Hear => self.hear(),
            Step::Answer => {
                self.answer();
            }
            Step::Talk => self.talk(),
            Step::Reload(at) => {
                let run = self.fresh();
                if let Some((letter, _)) = self.pages[*at].asked.take() {
                    self.thread.let_go(letter);
                }
                self.pages[*at] = page(run, Of::Here, &self.device);
            }
            Step::Restart => {
                let run = self.fresh();
                self.thread = thread(run, &self.device);
                self.on_the_way = None;
                self.told &= matches!(self.device, Device::Lasting { .. });
                for page in &mut self.pages {
                    if page.asked.take().is_some() {
                        let ended = Spoken::Other(SERVER.to_owned(), Heard::Unreached);
                        page.live.step(Msg::Heard(ended));
                    }
                }
            }
            Step::Copy => self.copy = self.office.clone(),
            Step::Backup => {
                let run = self.fresh();
                let had = self.office.record().prints.len();
                self.office = office(100 + run, &self.copy);
                self.forgot |= self.office.record().prints.len() < had;
            }
        }
        self.keep_all();
        self.had();
    }

    fn had(&mut self) {
        let record = self.office.record();
        let names = record
            .prints
            .iter()
            .map(|print| Hash::of_bytes(print.as_bytes()).to_hex());
        self.had
            .extend(names.filter(|name| !record.refused.contains_key(name)));
    }

    /// The device keeps what it is given, and tells the others.
    fn keep_all(&mut self) {
        while let Device::Lasting { things: kept } = &mut self.device {
            let mut given = Vec::new();
            let asks = [says_of(&self.thread.lines(), &Holder::Device)];
            let asks = asks.into_iter().chain(
                self.pages
                    .iter()
                    .map(|page| says(&page.live, &Holder::Device)),
            );
            for (at, ask) in asks.enumerate() {
                if let Some(Syncing::Send {
                    letter: Gives::Device(letter),
                    ..
                }) = ask
                    && let things = keeps(&letter)
                    && !things.is_empty()
                {
                    given.push((at, things));
                }
            }
            if given.is_empty() {
                return;
            }
            for (from, things) in given {
                let new = things.iter().filter(|thing| !kept.contains(thing)).cloned();
                let new: Vec<Thing> = new.collect();
                kept.extend(new);
                for at in 0..=self.pages.len() {
                    let things = things.clone();
                    let line = if at == from {
                        Line::Took { things }
                    } else {
                        Line::Heard { things }
                    };
                    let spoken = Spoken::Device(Heard::Took(Says::Device(line)));
                    match at.checked_sub(1) {
                        None => self.thread.heard(spoken),
                        Some(page) => self.pages[page].live.step(Msg::Heard(spoken)),
                    }
                }
            }
        }
    }

    fn signature(&self, at: usize) -> Option<Spoken<Says>> {
        let ask = match at.checked_sub(1) {
            None => says_of(&self.thread.lines(), &Holder::Device),
            Some(page) => says(&self.pages[page].live, &Holder::Device),
        };
        signs::<P>(Of::Here, ask)
    }

    fn sign(&mut self, at: usize) {
        let Some(spoken) = self.signature(at) else {
            return;
        };
        match at.checked_sub(1) {
            None => self.thread.heard(spoken),
            Some(page) => self.pages[page].live.step(Msg::Heard(spoken)),
        }
    }

    /// Whoever waits for the network tries again, as after a while.
    fn wakes(&mut self) {
        let online = || Spoken::Other(SERVER.to_owned(), Heard::Online);
        self.thread.heard(online());
        for page in &mut self.pages {
            page.live.step(Msg::Heard(online()));
        }
    }

    fn post(&mut self, at: usize) {
        let page = &mut self.pages[at];
        let now = says(&page.live, &server());
        if page.asked.as_ref().map(|(_, said)| said) == now.as_ref() {
            return;
        }
        if let Some((letter, _)) = page.asked.take() {
            self.thread.let_go(letter);
        }
        if let Some(Syncing::Send {
            letter: Gives::Server(posted),
            readings,
        }) = &now
        {
            let body = serde_json::json!({ "letter": posted, "readings": readings }).to_string();
            self.letters += 1;
            let letter = Letter(self.letters);
            let sent = Sent::read(body.as_bytes()).expect("a send");
            self.thread.asked(letter, sent);
            page.asked = now.map(|now| (letter, now));
        }
    }

    fn send(&mut self) {
        let Some(Syncing::Send { letter, .. }) = says_of(&self.thread.lines(), &server()) else {
            return;
        };
        let heard = if self.network {
            let body = serde_json::json!({ "letter": letter, "readings": [] }).to_string();
            Heard::read(
                self.office
                    .send(&P::sender(), &body)
                    .expect("answers")
                    .as_bytes(),
            )
        } else {
            Heard::Unreached
        };
        self.on_the_way = Some((letter, heard));
    }

    /// An answer to a letter that the thread says no more is not told to it.
    fn hear(&mut self) {
        let Some((sent, heard)) = self.on_the_way.take() else {
            return;
        };
        if let Some(Syncing::Send { letter, .. }) = says_of(&self.thread.lines(), &server())
            && letter == sent
        {
            self.told |= matches!(heard, Heard::Took(_));
            self.thread.heard(Spoken::Other(SERVER.to_owned(), heard));
        }
    }

    fn answer(&mut self) -> usize {
        let answers = self.thread.answers();
        let given = answers.len();
        for Answered { letter, answer } in answers {
            let page = self.pages.iter_mut().find(|page| {
                let asked = page.asked.as_ref();
                asked.is_some_and(|(asked, _)| *asked == letter)
            });
            let page = page.expect("a letter let go is not answered");
            page.asked = None;
            let answer = match answer {
                Answer::Done { body } => Heard::Took(Says::Server(body)),
                Answer::Unreached => Heard::Unreached,
                Answer::Refused { words, .. } => panic!("{words}"),
            };
            page.live
                .step(Msg::Heard(Spoken::Other(SERVER.to_owned(), answer)));
        }
        given
    }

    /// Letters go and answers come until nobody has more to say.
    fn talk(&mut self) {
        for _ in 0..20 {
            let before = (self.shown(), says_of(&self.thread.lines(), &server()));
            for at in 0..=self.pages.len() {
                self.sign(at);
            }
            self.keep_all();
            for at in 0..self.pages.len() {
                self.post(at);
            }
            self.keep_all();
            self.send();
            self.had();
            self.hear();
            let given = self.answer();
            self.keep_all();
            let now = (self.shown(), says_of(&self.thread.lines(), &server()));
            if given == 0 && now == before {
                return;
            }
        }
        panic!("the thread and its pages talk without an end");
    }

    /// Whether the server has it that the key of this device signs no more.
    fn revoked(&self) -> bool {
        let prints = self.office.record().prints;
        prints.iter().any(|print| print.starts_with("KeyRevoked("))
    }

    /// Whether each page takes the server for reached.
    fn reaches(&self) -> Vec<bool> {
        let pages = self.pages.iter();
        let reach = pages.map(|page| page.live.other(SERVER).expect("the page runs"));
        reach.map(|reach| reach == Reach::Here).collect()
    }

    fn shown(&self) -> Vec<Shown> {
        let shown = self.pages.iter().map(|page| {
            let titles = P::titles(page.live.known().expect("the page runs"));
            let own = titles.own.values().flatten();
            let own = own
                .map(|(name, written)| (name.0.clone(), written.standing.others[SERVER].clone()));
            let value = titles.at.as_ref().map(|_| titles.value.clone());
            (value, own.collect())
        });
        shown.collect()
    }
}

fn server() -> Holder {
    prosopon_store::server::server()
}

fn says<S: Shared<Store: Store<Letter = Gives>>>(
    live: &Live<S>,
    holder: &Holder,
) -> Option<Syncing<Gives>> {
    live.sources().iter().find_map(|(_, source)| match source {
        Source::Store(telling) if telling.holder == *holder => Some(telling.syncing.clone()),
        Source::Store(_) | Source::Undo(_) | Source::Waits(_) => None,
    })
}

fn says_of(
    lines: &viewtree::subs::Subs<Slot, Telling<Gives>>,
    holder: &Holder,
) -> Option<Syncing<Gives>> {
    let line = lines.get(&Slot::Store(holder.clone()));
    line.map(|telling| telling.syncing.clone())
}

/// Whatever happens to the pages, the thread, the network and the server: a page never says that the server has what no
/// server ever had, and shows no value before the server said one. Where the device keeps it, a page never takes back that the
/// server has it. After all that, what [`ends`] says holds.
fn plays<P: Setting>(keeps: bool, steps: &[Step]) -> Result<(), TestCaseError> {
    let mut world = World::<P>::new(if keeps {
        Device::Lasting { things: Vec::new() }
    } else {
        Device::Barred
    });
    let mut written = BTreeSet::new();
    let mut read = BTreeSet::new();
    let mut said_of = BTreeSet::new();
    for step in steps {
        let blank: Vec<bool> = world
            .shown()
            .iter()
            .map(|(value, _)| value.is_none())
            .collect();
        world.take(step);
        for ((value, _), blank) in world.shown().iter().zip(blank) {
            prop_assert!(
                value.is_none() || !blank || world.told,
                "{:?} is said by nobody",
                value
            );
        }
        if let Step::Write(at, title) = step {
            let title = format!("{title}-{}", world.count);
            let shown = world.shown().swap_remove(*at).0;
            prop_assert!(
                shown.is_none_or(|titles| titles.contains(&title)),
                "{} is not shown",
                title
            );
            written.insert(title);
        }
        for (_, own) in world.shown() {
            let names: BTreeSet<String> = own.iter().map(|(name, _)| name.clone()).collect();
            prop_assert!(
                !keeps || names.is_superset(&said_of),
                "{:?} is lost: {:?}",
                said_of,
                names
            );
            said_of.extend(names);
            for (name, said) in own {
                prop_assert!(
                    said != Said::Has || world.had.contains(&name),
                    "{} is not there",
                    name
                );
                prop_assert!(
                    said == Said::Has || !keeps || !read.contains(&name),
                    "{} was there",
                    name
                );
                if said == Said::Has {
                    read.insert(name);
                }
            }
        }
    }
    ends(&mut world, keeps, &written)
}

/// Once there is a network, each page shows what the server has, which is every write that it did not refuse, says so of
/// each, and takes the server for reached. Without a network none does. A thread and a page that open after that show the
/// same values. Where the browser keeps nothing, a write may go with its page.
fn ends<P: Setting>(
    world: &mut World<P>,
    keeps: bool,
    written: &BTreeSet<String>,
) -> Result<(), TestCaseError> {
    world.take(&Step::Network(true));
    world.take(&Step::Talk);
    prop_assert_eq!(world.reaches(), [true, true]);
    prop_assert!(
        (0..=world.pages.len()).all(|at| world.signature(at).is_none()),
        "a signature is asked for again"
    );
    let there = world.office.read::<Titles>().expect("reads");
    let taken: BTreeSet<String> = written
        .iter()
        .filter(|title| !title.starts_with("bread"))
        .cloned()
        .collect();
    prop_assert!(
        written
            .iter()
            .all(|title| taken.contains(title) || !there.contains(title))
    );
    // What the office has not: the key was taken back before the office heard of it. The office judges no such write, so
    // it says no word of the bread among them.
    let apart: BTreeSet<String> = taken.difference(&there).cloned().collect();
    if world.revoked() {
        let counts: BTreeSet<String> = taken.intersection(&there).cloned().collect();
        prop_assert!(counts.is_subset(&world.stood), "{:?}", counts);
    } else {
        prop_assert!(!keeps || apart.is_empty(), "{:?}", apart);
    }
    for (value, own) in world.shown() {
        let value = value.expect("the server said it");
        let more: BTreeSet<String> = value.difference(&there).cloned().collect();
        prop_assert!(there.is_subset(&value));
        prop_assert!(
            !keeps || apart.is_subset(&more),
            "{:?} over {:?}",
            apart,
            more
        );
        prop_assert!(
            more.is_empty() || world.revoked() && more.is_subset(written),
            "{:?}",
            more
        );
        let open = own
            .iter()
            .filter(|(_, said)| !matches!(said, Said::Has | Said::Refused { .. }));
        // An office that forgot has had a write that it does not count: it lost the write and heard of the revocation
        // first, or it lost the revocation and took the write first.
        let open = open.count();
        prop_assert!(
            open == more.len() || world.forgot && open < more.len(),
            "{:?} of {:?}",
            own,
            more
        );
    }
    world.take(&Step::Network(false));
    world.take(&Step::Talk);
    prop_assert_eq!(world.reaches(), [false, false]);
    world.take(&Step::Network(true));
    world.take(&Step::Talk);
    prop_assert_eq!(world.reaches(), [true, true]);
    let last = world.shown().swap_remove(0).0.expect("the server said it");
    for step in [
        Step::Network(false),
        Step::Restart,
        Step::Reload(0),
        Step::Talk,
    ] {
        world.take(&step);
    }
    let shows = world.shown().swap_remove(0).0;
    prop_assert!(
        shows == keeps.then_some(last.clone()) || shows.is_none() && last.is_empty(),
        "{:?}",
        shows
    );
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn the_pages_of_a_thread_show_what_the_server_has(keeps in any::<bool>(), steps in vec(step(), 1..24)) {
        plays::<Session>(keeps, &steps)?;
    }

    #[test]
    fn the_pages_of_a_thread_show_the_signed_writes_that_the_server_has(keeps in any::<bool>(), steps in vec(step(), 1..24)) {
        plays::<Signed>(keeps, &steps)?;
    }
}

/// A write in one page, and one of another device, give the readings of the thread and of both pages as many events in a
/// large store as in a small one. A page applies its own write again each time that it draws it over the value.
#[test]
fn a_write_gives_no_reading_the_whole_store() {
    let cost = |held: usize| {
        let mut world = World::<Session>::new(Device::Lasting { things: Vec::new() });
        for _ in 0..held {
            world.take(&Step::Elsewhere);
        }
        world.take(&Step::Talk);
        assert_eq!(world.shown()[1].0.as_ref().map(BTreeSet::len), Some(held));
        [Step::Write(0, "tea"), Step::Elsewhere].map(|step| {
            GIVEN.set(0);
            world.take(&step);
            world.take(&Step::Network(true));
            world.take(&Step::Talk);
            GIVEN.get()
        })
    };
    let few = cost(5);
    assert_eq!(few, cost(60));
    assert!(few.iter().all(|given| *given > 0), "{few:?}");
}
