//! Several pages read one store over a thread, which has its own lines to the device and to the server.

mod support;

use std::cell::Cell;
use std::collections::BTreeSet;

use prodrome::dag::Dag;
use prodrome::event::{
    Envelope, EventKind, Hash, TodoEvent, canonical, canonical_envelope, mk_created,
};
use prodrome::literal::Datetime;
use prodrome::reference::Todo;
use prodrome::schema::both::Both;
use prodrome::schema::side::Side;
use prodrome::sign::mk_key_revoked;
use proptest::collection::vec;
use proptest::prelude::*;
use prosopon::Device;
use prosopon::letters::{Answered, Letter};
use prosopon_store::objects::History;
use prosopon_store::office::{Asks, Office};
use prosopon_store::proof::{Session, Signed, signed_by};
use prosopon_store::server::{Gives, SERVER, Says, Server, server};
use prosopon_store::shelf::{Folded, Recorded, Shelf};
use prosopon_store::tells::{Readings, Sent};
use prosopon_store::thread::Thread;
use support::{Kind, Of, Setting, Tab, ada, keep_all, root, secret, shelf, signature, vocabulary};
use viewtree::live::{Heard, Live, Msg, Reach, Spoken, Syncing};
use viewtree::replica::Computes;
use viewtree::state::{Known, KnownPart, Part, Said, Shared, Writers};
use viewtree::{Answer, Parts};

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
        let titles = events
            .into_iter()
            .filter_map(|(_, event)| Self::event(event));
        Ok(titles.collect())
    }
}

/// The pages of a world.
trait Pages: Setting {
    /// What a page of it knows.
    type Pantry: Shared<Store = Shelf<Titles, Self, Server>>;
    fn page(store: Shelf<Titles, Self, Server>) -> Live<Self::Pantry>;
    fn write(title: String) -> Msg<Self::Pantry>;
    fn titles(known: &Known<Self::Pantry>) -> &KnownPart<Titles>;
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

impl Pages for Session {
    type Pantry = Pantry;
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
    fn revoked(_: &Office<Titles>) -> Vec<String> {
        Vec::new()
    }
}

impl Pages for Signed {
    type Pantry = Locked;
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

fn no_bread(event: &Kind) -> Option<String> {
    match Both::side(event) {
        Side::Left(TodoEvent {
            kind: EventKind::Created { text, .. },
            ..
        }) if text.starts_with("bread") => Some("No bread.".to_owned()),
        _ => None,
    }
}

fn begun<P: Pages>(run: u8) -> Office<Titles, P> {
    P::office(run).judging(no_bread as Asks<Titles>)
}

/// The office that has this run, and `record`.
fn office<P: Pages>(run: u8, record: &Office<Titles, P>) -> Office<Titles, P> {
    let mut office = begun(run);
    office.restore(&record.record()).expect("the record reads");
    office
}

/// What a page shows: the titles, once it knows them, and where each own write stands with the server.
type Shown = (Option<BTreeSet<String>>, Vec<(String, Said)>);

struct Page<P: Pages> {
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

struct World<P: Pages> {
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

fn thread<P: Pages>(run: u8, device: &Device) -> Thread<Titles, P> {
    let readings = Readings::default().reading::<Titles>("titles");
    Thread::new(shelf(run, Of::Here, device), readings)
}

fn page<P: Pages>(run: u8, of: Of, device: &Device) -> Page<P> {
    Page {
        live: P::page(shelf(run, of, device)),
        asked: None,
    }
}

impl<P: Pages> World<P> {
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
                if let Some(signed) = signature::<P>(Of::Elsewhere, &other.live) {
                    other.live.step(Msg::Heard(signed));
                }
                let Some(Syncing::Send {
                    letter: Gives::Server(letter),
                    ..
                }) = other.live.says(&server())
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

    /// The thread, and then each page.
    fn tabs(&mut self) -> Vec<&mut dyn Tab> {
        let mut tabs: Vec<&mut dyn Tab> = vec![&mut self.thread];
        tabs.extend(
            self.pages
                .iter_mut()
                .map(|page| &mut page.live as &mut dyn Tab),
        );
        tabs
    }

    fn keep_all(&mut self) {
        let mut device = self.device.clone();
        keep_all(&mut device, &mut self.tabs());
        self.device = device;
    }

    fn sign(&mut self, at: usize) {
        let tab = &mut self.tabs()[at];
        if let Some(spoken) = signature::<P>(Of::Here, *tab) {
            tab.hears(spoken);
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
        let now = page.live.says(&server());
        if page.asked.as_ref().map(|(_, said)| said) == now.as_ref() {
            return;
        }
        if let Some((letter, _)) = page.asked.take() {
            self.thread.let_go(letter);
        }
        if let Some(Syncing::Send {
            letter: Gives::Server(posted),
            needs,
        }) = &now
        {
            let body = serde_json::json!({ "letter": posted, "needs": needs }).to_string();
            self.letters += 1;
            let letter = Letter(self.letters);
            let sent = Sent::read(body.as_bytes()).expect("a send");
            self.thread.asked(letter, sent);
            page.asked = now.map(|now| (letter, now));
        }
    }

    fn send(&mut self) {
        let Some(Syncing::Send { letter, needs }) = self.thread.says(&server()) else {
            return;
        };
        let heard = if self.network {
            let body = serde_json::json!({ "letter": letter, "needs": needs }).to_string();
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
        if let Some(Syncing::Send { letter, .. }) = self.thread.says(&server())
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
            let before = (self.shown(), self.thread.says(&server()));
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
            let now = (self.shown(), self.thread.says(&server()));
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

/// Whatever happens to the pages, the thread, the network and the server: a page never says that the server has what no
/// server ever had, and shows no value before the server said one. Where the device keeps it, a page never takes back that the
/// server has it. After all that, what [`ends`] says holds.
fn plays<P: Pages>(keeps: bool, steps: &[Step]) -> Result<(), TestCaseError> {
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
/// each, and takes the server for reached. A write whose key was taken back before the server heard of the write is the
/// exception: the page shows it still, and the server does not. Without a network none does. A thread and a page that open
/// after that show the same values. Where the browser keeps nothing, a write may go with its page.
fn ends<P: Pages>(
    world: &mut World<P>,
    keeps: bool,
    written: &BTreeSet<String>,
) -> Result<(), TestCaseError> {
    world.take(&Step::Network(true));
    world.take(&Step::Talk);
    prop_assert_eq!(world.reaches(), [true, true]);
    prop_assert!(
        world
            .tabs()
            .into_iter()
            .all(|tab| signature::<P>(Of::Here, tab).is_none()),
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

/// A server that refuses the thread refuses a page that wrote, and not one that did not, also where the device never had an
/// answer and so sends the genesis.
#[test]
fn a_page_that_wrote_nothing_waits_while_the_server_refuses_the_thread() {
    for wrote in [false, true] {
        let mut world = World::<Session>::new(Device::Barred);
        if wrote {
            world.take(&Step::Write(0, "tea"));
        }
        world.post(0);
        world.send();
        let refused = Heard::Refused("signed out".to_owned());
        world
            .thread
            .heard(Spoken::Other(SERVER.to_owned(), refused));
        assert_eq!(world.thread.answers().len(), usize::from(wrote));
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
