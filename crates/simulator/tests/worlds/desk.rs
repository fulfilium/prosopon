//! The desk of the example, whose requests Ada answers on a phone, in two tabs, and on a laptop. The page and the desk
//! are the ones that a browser runs (`prosopon_example::desk`). What is the world's own is what goes wrong: a device
//! that nobody admitted, a clock that somebody sets, and a desk that begins again from a backup.

use std::collections::{BTreeMap, BTreeSet};

use prodrome::event::Hash;
use prodrome::sign::Secret;
use prosopon::{Device, Given, Never, Thing, Unsigned};
use prosopon_example::desk::{
    Act, Answering, Asked, Backup, Closed, Counter, Desk, Machine, Opening, Says, Till,
};
use prosopon_store::office::{Record, Verdict};
use prosopon_store::proof::signed;
use prosopon_store::run::Run;
use prosopon_store::server::Gives;
use prosopon_store::shelf::CameIn;
use serde_json::json;
use simulator::{Deed, Listening, Listens, Mail, Model, Pushed, Request, Served, System, World};
use viewtree::live::{Source, Syncing, Telling};
use viewtree::page::{Msg, Paged};
use viewtree::state::KnownPart;

/// Where a page is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Who {
    Phone,
    /// A second tab of the phone.
    Tab,
    Laptop,
    /// Bo, who signs in on the phone when Ada has signed out. The desk knows Bo by the laptop's name. The host opens
    /// another device store for Bo, which has another key.
    Bo,
}

pub const PLACES: &[Who] = &[Who::Phone, Who::Tab, Who::Laptop];

impl Who {
    pub const fn device(self) -> Self {
        match self {
            Who::Phone | Who::Tab => Who::Phone,
            Who::Laptop => Who::Laptop,
            Who::Bo => Who::Bo,
        }
    }

    const fn machine(self) -> Machine {
        match self {
            Who::Phone | Who::Tab => Machine::Phone,
            Who::Laptop | Who::Bo => Machine::Laptop,
        }
    }

    /// The key that the device of this place holds.
    fn secret(self) -> Secret {
        let seed = match self {
            Who::Phone | Who::Tab => "b",
            Who::Laptop => "c",
            Who::Bo => "d",
        };
        Secret::new(&seed.repeat(64)).expect("64 hex digits")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Do {
    Answers(&'static str, Says),
    /// Ada takes back what this page answered last, if it still offers that.
    TakesBack,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Happen {
    Asks(&'static str, i64),
    /// Somebody admits the device of this place.
    Admits(Who),
    /// The desk makes a backup of its store.
    Saves,
    /// The desk lost its store, and begins again with the last backup.
    Restores,
    /// Somebody sets the clock of this device so many ms fast. A clock that is slow has a number below zero.
    Sets(Who, i64),
}

#[derive(Clone)]
pub struct Server {
    desk: Counter,
    runs: u8,
    saved: Backup,
    /// The names of what the desk ever asked.
    asked: BTreeSet<Hash>,
    /// How fast the clock of each device is, in ms.
    clocks: BTreeMap<Who, i64>,
}

/// The desk's run of this number.
fn begin(run: u8, till: Till, saved: &Backup) -> Counter {
    Counter::open(Run::from([run; 32]), till, saved).expect("the desk reads its backup")
}

impl Server {
    pub fn new() -> Self {
        let saved = Backup::default();
        Self {
            desk: begin(255, Till::default(), &saved),
            runs: 255,
            saved,
            asked: BTreeSet::new(),
            clocks: BTreeMap::new(),
        }
    }

    /// What the desk said of the write of this name, if it has it.
    pub fn verdict(&self, name: &Hash) -> Option<Verdict> {
        self.desk.office.verdict(name)
    }

    /// The words of each write that the desk refused.
    pub fn refused(&self) -> BTreeMap<Hash, String> {
        let refused = self.desk.office.record().refused.into_iter();
        let named = |(name, words): (String, String)| (Hash::new(&name).expect("a name"), words);
        refused.map(named).collect()
    }

    /// The names of what the desk ever asked, also of what a backup does not have.
    pub fn asks(&self) -> &BTreeSet<Hash> {
        &self.asked
    }

    /// The answers that closed a request.
    pub fn closed(&self) -> &BTreeMap<String, Closed> {
        &self.desk.office.judge().closed
    }

    /// The amount that the desk asks for now.
    pub fn amount(&self, id: &str) -> Option<i64> {
        let requests = self.desk.office.read::<Desk>().expect("the desk reads");
        requests.get(id).map(|asked| asked.amount)
    }
}

/// What the page listens to.
pub struct Hears(Source<Gives>);

impl From<Source<Gives>> for Hears {
    fn from(source: Source<Gives>) -> Self {
        Self(source)
    }
}

impl Listening for Hears {
    type Local = Never;
    type Key = Never;
    type From = &'static str;
    type Way = ();

    fn source(self) -> Listens<Never, Never, &'static str, ()> {
        let store = |source: Source<Vec<Given>>| Listens::Store { source, way: () };
        let Telling { holder, syncing } = match self.0 {
            Source::Undo(undo) => return store(Source::Undo(undo)),
            Source::Waits(wait) => return store(Source::Waits(wait)),
            Source::Store(telling) => telling,
        };
        let syncing = match syncing {
            Syncing::Send {
                letter: Gives::Server(letter),
                readings,
            } => {
                let words = json!({ "letter": letter, "readings": readings }).to_string();
                return Listens::Record { to: "/desk", words };
            }
            Syncing::Send {
                letter: Gives::Device(letter),
                readings,
            } => Syncing::Send { letter, readings },
            Syncing::Listen {
                letter: Gives::Device(letter),
            } => Syncing::Listen { letter },
            // The server speaks only when it is asked.
            Syncing::Listen {
                letter: Gives::Server(_),
            }
            | Syncing::Wait => Syncing::Wait,
        };
        store(Source::Store(Telling { holder, syncing }))
    }
}

impl World for Server {
    type Page = Paged<Answering>;
    type Hears = Hears;
    type Who = Who;
    type Act = Do;
    type Event = Happen;

    fn clock(&self, who: Who, now: i64) -> i64 {
        let fast = self.clocks.get(&who.device()).copied().unwrap_or(0);
        (now + fast).max(0)
    }

    fn flags(&self, who: Who, held: &Device, now: i64, nth: usize) -> String {
        let run = format!("{nth:064x}");
        let now = self.clock(who, now);
        let key = who.secret().public();
        json!({ "machine": who.machine(), "key": key.as_str(), "run": run, "now": now, "device": held }).to_string()
    }

    fn acts(&self, _: Who, act: &Do) -> Vec<Deed<Msg<Answering>, Never>> {
        vec![match *act {
            Do::Answers(id, says) => Deed::Tells(Msg::Act(Act::Answers(id.to_owned(), says))),
            Do::TakesBack => Deed::Undoes,
        }]
    }

    fn device(&self, who: Who) -> Who {
        who.device()
    }

    fn signs(&self, who: Who, unsigned: &Unsigned) -> Thing {
        signed(unsigned, &who.secret()).expect("the page asks for a signature of an object")
    }

    /// The desk is a server of record, so no letter goes by a mailbox.
    fn mail(&self, _: Who, _: &str, (): &()) -> Mail<&'static str> {
        Mail {
            to: "/desk",
            from: "/desk",
            after: String::new(),
        }
    }

    fn serve(
        &mut self,
        who: Who,
        _: i64,
        request: Request<Never, Never, &'static str>,
    ) -> Served<Who, &'static str> {
        let words = match request {
            Request::Letter { words, .. } => words,
            Request::Post { body: never, .. } | Request::Own(never) => match never {},
        };
        Served {
            answer: self
                .desk
                .send(&who.secret().public(), &words)
                .expect("a letter that reads"),
            pushed: Vec::new(),
        }
    }

    fn happens(&mut self, now: i64, happens: Happen) -> Vec<Pushed<Who, &'static str>> {
        match happens {
            Happen::Asks(id, amount) => {
                let at = u64::try_from(now).expect("a schedule is after 1970");
                let name = self.desk.asks(id, amount, at).expect("a sum of money");
                self.asked.insert(name);
            }
            Happen::Admits(who) => {
                let admits = self.desk.admits(who.machine(), who.secret().public());
                admits.expect("each device has a name");
            }
            Happen::Saves => self.saved = self.desk.backup(),
            Happen::Restores => {
                self.runs -= 1;
                let till = self.desk.office.judge().clone();
                self.desk = begin(self.runs, till, &self.saved);
            }
            Happen::Sets(who, fast) => {
                self.clocks.insert(who.device(), fast);
            }
        }
        Vec::new()
    }
}

/// What of the journal that an earlier program kept on the device of `who` comes in to the page that opens there.
pub fn comes_in(system: &System<Server>, who: Who, journal: &Record) -> CameIn {
    let flags = system
        .world()
        .flags(who, &system.held(who), system.now(), 0);
    let opening: Opening = prodrome_json::from_str(&flags).expect("flags that read");
    opening.comes_in(journal).expect("a journal that reads")
}

/// The requests that the page of a model has.
pub fn asked(page: &Model<Server>) -> &KnownPart<Desk> {
    &page.known().expect("the shelf reads").asked
}

/// What the page of a model shows, by request.
pub fn shown(page: &Model<Server>) -> &BTreeMap<String, Asked> {
    &asked(page).value
}
