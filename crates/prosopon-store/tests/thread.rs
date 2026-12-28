//! Several pages read one store over a thread, which has its own lines to the device and to the server.

use std::cell::Cell;
use std::collections::BTreeSet;

use prodrome::composed::{self, Composed};
use prodrome::event::{Actor, EventKind, Hash, TodoEvent, canonical, mk_created};
use prodrome::literal::Datetime;
use prodrome::reference::Todo;
use prodrome::schema::Schema;
use prodrome::schema::both::Both;
use prodrome::schema::side::Side;
use proptest::collection::vec;
use proptest::prelude::*;
use prosopon::letters::{Answered, Letter};
use prosopon::{Device, Given, Line, Thing};
use prosopon_store::objects::History;
use prosopon_store::office::{Asks, Office};
use prosopon_store::proof::{Session, Writer};
use prosopon_store::run::Run;
use prosopon_store::server::{Gives, SERVER, Says, Server, Stored, genesis};
use prosopon_store::shelf::{Folded, Recorded, Shelf};
use prosopon_store::tells::{Readings, Sent};
use prosopon_store::thread::Thread;
use viewtree::live::{Heard, Live, Msg, Reach, Slot, Source, Spoken, Syncing, Telling};
use viewtree::replica::Computes;
use viewtree::state::{Holder, Part, Said, Writers};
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

impl Folded<Titles> for Titles {
    fn read(history: &History<'_, Kind, Session>) -> Result<BTreeSet<String>, String> {
        let titles: Vec<String> = history.events()?.filter_map(Self::event).collect();
        given(titles.len());
        Ok(titles.into_iter().collect())
    }
}

#[derive(Parts)]
#[expect(dead_code, reason = "it names the parts and is never a value")]
#[store(Shelf<Titles, Session, Server>)]
struct Pantry {
    #[place(shared = "titles")]
    titles: Titles,
}

fn vocabulary() -> <Kind as Schema>::Vocabulary {
    composed::vocabulary::<Todo>().expect("admits")
}

fn ada() -> Actor {
    writer(0).actor
}

fn writer(run: u8) -> Writer<()> {
    Writer::session(Run::from([run; 32]), "ada", 0).expect("an actor")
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
    genesis::<Titles>("example.test").expect("begins")
}

/// The office that has this run, and `record`.
fn office(run: u8, record: &Office<Titles>) -> Office<Titles> {
    let mut office = begun(run);
    office.restore(&record.record()).expect("the record reads");
    office
}

fn begun(run: u8) -> Office<Titles> {
    Office::<Titles>::open(&vocabulary(), writer(run), "example.test", [])
        .expect("opens")
        .judging(no_bread as Asks<Titles>)
}

/// What a page shows: the titles, once it knows them, and where each own write stands with the server.
type Shown = (Option<BTreeSet<String>>, Vec<(String, Said)>);

struct Page {
    live: Live<Pantry>,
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
        3 => Just(Step::Send),
        3 => Just(Step::Hear),
        3 => Just(Step::Answer),
        3 => Just(Step::Talk),
        1 => (0..2_usize).prop_map(Step::Reload),
        1 => Just(Step::Restart),
        1 => Just(Step::Copy),
        1 => Just(Step::Backup),
    ]
}

struct World {
    office: Office<Titles>,
    copy: Office<Titles>,
    /// Every name that an office ever had.
    had: BTreeSet<String>,
    device: Device,
    network: bool,
    thread: Thread<Titles>,
    /// What the thread sent last, and what comes back.
    on_the_way: Option<(Gives, Heard<Says, String>)>,
    pages: Vec<Page>,
    /// Whether the thread can know what the server has: the server told it, or told one before it that the device kept from.
    told: bool,
    count: u8,
    letters: u32,
}

fn thread(run: u8, device: &Device) -> Thread<Titles> {
    let readings = Readings::default().reading::<Titles>("titles");
    let store = Shelf::open(&vocabulary(), writer(run), &begins(), device).expect("opens");
    Thread::new(store, readings)
}

fn page(run: u8, device: &Device) -> Page {
    let store = Shelf::open(&vocabulary(), writer(run), &begins(), device).expect("opens");
    Page {
        live: Live::start(PantryReplica {
            store,
            titles: Computes::server("titles"),
        }),
        asked: None,
    }
}

fn keeps(given: &[Given]) -> Vec<Thing> {
    let things = given.iter().filter_map(|given| match given {
        Given::Root(root) => Some(root.thing.clone()),
        Given::Unsigned(_) | Given::Replace { .. } => None,
    });
    things.collect()
}

impl World {
    fn new(device: Device) -> Self {
        Self {
            office: begun(100),
            copy: begun(100),
            had: BTreeSet::new(),
            network: true,
            thread: thread(1, &device),
            on_the_way: None,
            pages: vec![page(2, &device), page(3, &device)],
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
                let update = Pantry::titles(format!("{title}-{n}"));
                self.pages[*at].live.step(Msg::Write(update, 5));
                // The device has a write before the person can do anything else.
                self.keep_all();
            }
            Step::Elsewhere => {
                let run = self.fresh();
                let mut other = page(run, &Device::Barred);
                let update = Pantry::titles(format!("salt-{run}"));
                other.live.step(Msg::Write(update, 5));
                let Some(Syncing::Send {
                    letter: Gives::Server(letter),
                    ..
                }) = says(&other.live, &server())
                else {
                    panic!("a page with a write sends it");
                };
                self.office.receive(&ada(), letter.0.prints).expect("takes");
            }
            Step::Network(up) => {
                self.network = *up;
                if *up {
                    self.wakes();
                }
            }
            Step::Post(at) => self.post(*at),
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
                self.pages[*at] = page(run, &self.device);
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
                self.office = office(100 + run, &self.copy);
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
                    && !letter.is_empty()
                {
                    given.push((at, keeps(&letter)));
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
            Heard::read(self.office.send(&ada(), &body).expect("answers").as_bytes())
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

    /// Whether each page takes the server for reached.
    fn reaches(&self) -> Vec<bool> {
        let pages = self.pages.iter();
        let reach = pages.map(|page| page.live.other(SERVER).expect("the page runs"));
        reach.map(|reach| reach == Reach::Here).collect()
    }

    fn shown(&self) -> Vec<Shown> {
        let shown = self.pages.iter().map(|page| {
            let known = page.live.known().expect("the page runs");
            let own = known.titles.own.values().flatten();
            let own = own
                .map(|(name, written)| (name.0.clone(), written.standing.others[SERVER].clone()));
            let value = known.titles.at.as_ref().map(|_| known.titles.value.clone());
            (value, own.collect())
        });
        shown.collect()
    }
}

fn server() -> Holder {
    prosopon_store::server::server()
}

fn says(live: &Live<Pantry>, holder: &Holder) -> Option<Syncing<Gives>> {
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

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// Whatever happens to the pages, the thread, the network and the server: a page never says that the server has what no
    /// server ever had, and shows no value before the server said one. Where the device keeps it, a page never takes back that the
    /// server has it. Once there is a network, each page shows what the server has, which is every write that it did not
    /// refuse, says so of each, and takes the server for reached. Without a network none does. A thread and a page that open
    /// after that show the same values. Where the browser keeps nothing, a write may go with its page.
    #[test]
    fn the_pages_of_a_thread_show_what_the_server_has(keeps in any::<bool>(), steps in vec(step(), 1..24)) {
        let mut world = World::new(if keeps { Device::Lasting { things: Vec::new() } } else { Device::Barred });
        let mut written = BTreeSet::new();
        let mut read = BTreeSet::new();
        for step in &steps {
            let blank: Vec<bool> = world.shown().iter().map(|(value, _)| value.is_none()).collect();
            world.take(step);
            for ((value, _), blank) in world.shown().iter().zip(blank) {
                prop_assert!(value.is_none() || !blank || world.told, "{:?} is said by nobody", value);
            }
            if let Step::Write(_, title) = step {
                written.insert(format!("{title}-{}", world.count));
            }
            for (_, own) in world.shown() {
                for (name, said) in own {
                    prop_assert!(said != Said::Has || world.had.contains(&name), "{} is not there", name);
                    prop_assert!(said == Said::Has || !keeps || !read.contains(&name), "{} was there", name);
                    if said == Said::Has {
                        read.insert(name);
                    }
                }
            }
        }
        world.take(&Step::Network(true));
        world.take(&Step::Talk);
        prop_assert_eq!(world.reaches(), [true, true]);
        let there = world.office.read::<Titles>().expect("reads");
        for title in &written {
            let refused = title.starts_with("bread");
            prop_assert!(!(refused && there.contains(title)), "{}", title);
            prop_assert!(refused || !keeps || there.contains(title), "{}", title);
        }
        for (value, own) in world.shown() {
            prop_assert_eq!(value.as_ref(), Some(&there));
            let settled = own.iter().all(|(_, said)| matches!(said, Said::Has | Said::Refused { .. }));
            prop_assert!(settled, "{:?}", own);
        }
        world.take(&Step::Network(false));
        world.take(&Step::Talk);
        prop_assert_eq!(world.reaches(), [false, false]);
        world.take(&Step::Network(true));
        world.take(&Step::Talk);
        prop_assert_eq!(world.reaches(), [true, true]);
        for step in [Step::Network(false), Step::Restart, Step::Reload(0), Step::Talk] {
            world.take(&step);
        }
        let shows = world.shown().swap_remove(0).0;
        prop_assert!(shows == keeps.then_some(there.clone()) || shows.is_none() && there.is_empty(), "{:?}", shows);
    }
}

/// A write in one page, and one of another device, give the readings of the thread and of both pages as many events in a
/// large store as in a small one. A page applies its own write again each time that it draws it over the value.
#[test]
fn a_write_gives_no_reading_the_whole_store() {
    let cost = |held: usize| {
        let mut world = World::new(Device::Lasting { things: Vec::new() });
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
