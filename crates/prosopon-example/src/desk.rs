//! A page on which a person answers requests, each with a yes or a no, and the desk that asks. A yes pays the amount
//! out, and nothing takes a payment back. The device keeps an answer and signs it with a key that the page never has. The
//! desk says which device signed it, takes one answer to a request, and only over the amount that it asks for now.
//!
//! The simulator plays this page and this desk under any order of events (`crates/simulator/tests/desk.rs`).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

use components::{Answered, Back, Go, Title, button, column, item, list, page, row};
use prodrome::declared::{Datum, Declaration, Declared};
use prodrome::event::{Actor, Hash as Name};
use prodrome::literal::{Datetime, Value, print_literal};
use prodrome::schema::Schema as _;
use prodrome::sign::{PublicKey, Secret};
use prodrome_json::FromJson;
use prosopon::{Device, Line, Never, Reply};
use prosopon_store::objects::{History, Write};
use prosopon_store::office::{Case, Judges, Office, Record, Verdict};
use prosopon_store::proof::{Keys, Signed, Writer};
use prosopon_store::run::Run;
use prosopon_store::server::{Says as Said, Server, genesis};
use prosopon_store::shelf::{Folded, Recorded, Shelf};
use serde::Serialize;
use viewtree::gap::Mark;
use viewtree::optic::{Each, Then, Via};
use viewtree::page::{Expresses, HostedPage, Writing};
use viewtree::replica::{Computes, Store as _};
use viewtree::state::{Holder, Known, Part, Set, Update, Writers};
use viewtree::{Answer, Handle, Node, Parts, Text};

use crate::Wire;

const SCHEMA: &str = "Schema(key='id', events=(\
    Event(name='Answers', fields=(Field(name='id', type=Text()), Field(name='at', type=Instant()), \
    Field(name='actor', type=Text()), Field(name='says', type=Text()))), \
    Event(name='Asks', fields=(Field(name='id', type=Text()), Field(name='at', type=Instant()), \
    Field(name='actor', type=Text()), Field(name='amount', type=Integer())))), registers=(\
    Register(name='amount', order=Discrete(), inflationary=False, writes=(Write(event='Asks', field='amount'),)), \
    Register(name='says', order=Discrete(), inflationary=False, writes=(Write(event='Answers', field='says'),))))";

/// The name of the store.
const DESK: &str = "desk";

/// How often the page reads its clock, in ms.
pub const TICK: u32 = 60_000;

/// An answer to a request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Says {
    Yes,
    No,
    /// The person took the answer back.
    Nothing,
}

impl Says {
    fn word(self) -> &'static str {
        match self {
            Says::Yes => "yes",
            Says::No => "no",
            Says::Nothing => "nothing",
        }
    }

    fn read(word: &str) -> Option<Self> {
        [Says::Yes, Says::No, Says::Nothing]
            .into_iter()
            .find(|says| says.word() == word)
    }
}

/// What is written about a request, whose id comes first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// The desk asks for this amount, for the first time or in place of another one.
    Asks(String, i64),
    Answers(String, Says),
}

/// A request as a person reads it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Asked {
    pub amount: i64,
    pub says: Says,
}

pub struct Desk;

impl Part for Desk {
    type Value = BTreeMap<String, Asked>;
    type Event = Event;
    type Key = String;
    const WRITERS: Writers = Writers::Commute;
    /// The shelf reads the history whole.
    fn apply(_: &mut Self::Value, _: &Event) {}
    fn key(event: &Event) -> String {
        let (Event::Asks(id, _) | Event::Answers(id, _)) = event;
        id.clone()
    }
}

impl Recorded for Desk {
    type Kind = Declared;
    fn print(event: &Event, at: Datetime, actor: &str) -> Result<String, String> {
        let at = print_literal(&Value::Datetime(at));
        let (Event::Asks(id, _) | Event::Answers(id, _)) = event;
        let id = print_literal(&Value::Str(id.clone()));
        Ok(match event {
            Event::Asks(_, amount) => {
                format!("Asks(id={id}, at={at}, actor='{actor}', amount={amount})")
            }
            Event::Answers(_, says) => {
                let says = says.word();
                format!("Answers(id={id}, at={at}, actor='{actor}', says='{says}')")
            }
        })
    }
    fn event(event: &Declared) -> Option<Event> {
        match event.data() {
            [Datum::Text(id), _, _, Datum::Integer(amount)] => {
                Some(Event::Asks(id.clone(), *amount))
            }
            [Datum::Text(id), _, _, Datum::Text(says)] => {
                Some(Event::Answers(id.clone(), Says::read(says)?))
            }
            _ => None,
        }
    }
}

/// The amount that the latest of `writes` asks for `of`. Two holders of the same writes read the same one.
fn amount(of: &str, writes: &[Write<'_, Declared>]) -> Option<i64> {
    let asks = writes
        .iter()
        .filter_map(|write| match Desk::event(write.event)? {
            Event::Asks(id, amount) if id == of => Some((write.event.at(), write.name, amount)),
            Event::Asks(..) | Event::Answers(..) => None,
        });
    asks.max().map(|(.., amount)| amount)
}

impl Folded<Desk, Signed> for Desk {
    /// What the desk's key proves, which is the desk's own writes and those of the devices that it knows. Over them
    /// stand the answers of this device, which its own key proves before the desk knows it.
    fn read(history: &History<'_, Declared, Signed>) -> Result<BTreeMap<String, Asked>, String> {
        let by = |root: &PublicKey| history.by(root).map_err(|e| e.to_string());
        let desk = by(&KEY.public())?;
        let own = by(history.root())?;
        let mut requests = BTreeMap::new();
        for write in &desk {
            if let Some(Event::Asks(id, _)) = Desk::event(write.event)
                && let Some(amount) = amount(&id, &desk)
            {
                let says = Says::Nothing;
                requests.insert(id, Asked { amount, says });
            }
        }
        for write in desk.iter().chain(&own) {
            if let Some(Event::Answers(id, says)) = Desk::event(write.event)
                && let Some(asked) = requests.get_mut(&id)
            {
                asked.says = says;
            }
        }
        Ok(requests)
    }
}

/// A device of the person who answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, FromJson)]
pub enum Machine {
    Phone,
    Laptop,
}

impl Machine {
    pub const ALL: [Self; 2] = [Machine::Phone, Machine::Laptop];

    /// The device that writes under this name.
    fn of(actor: &Actor) -> Option<Self> {
        let is = |machine: &Self| machine.word() == actor.as_str();
        Self::ALL.into_iter().find(is)
    }

    fn word(self) -> &'static str {
        match self {
            Machine::Phone => "phone",
            Machine::Laptop => "laptop",
        }
    }
}

/// The desk's key, which a page knows the public half of. The seed is in the source, so it protects nothing: this is an
/// example. It is made once, because to make a key takes some milliseconds.
static KEY: LazyLock<Secret> =
    LazyLock::new(|| Secret::new(&"a".repeat(64)).expect("64 hex digits"));

fn vocabulary() -> Result<Declaration, String> {
    Declaration::admit(SCHEMA).map_err(|no| no.detail)
}

/// Who writes under this name with `key`, whose public half is `root`.
fn writer<K>(run: Run, name: &str, key: K, root: PublicKey) -> Result<Writer<Keys<K>>, String> {
    Ok(Writer {
        run,
        actor: Actor::new(name).map_err(|e| e.to_string())?,
        key: Keys {
            key,
            root,
            roots: [KEY.public()].into(),
        },
        epoch: 0,
    })
}

/// The answer that closed a request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Closed {
    pub by: Name,
    /// Where it was given.
    pub on: Machine,
    pub amount: i64,
    pub says: Says,
}

/// The bank, which knows what was paid. It closes each request once.
#[derive(Debug, Clone, Default)]
pub struct Till {
    pub closed: BTreeMap<String, Closed>,
}

impl Till {
    /// The words in which it refuses, if it does.
    fn refuses(&mut self, case: &Case<'_, Desk, Signed>) -> Result<Option<String>, String> {
        let Some(Event::Answers(id, says)) = Desk::event(case.event) else {
            return Ok(Some("Only the desk asks.".to_owned()));
        };
        let Some(on) = Machine::of(case.event.actor()) else {
            return Ok(Some("Only a phone or a laptop answers.".to_owned()));
        };
        match self.closed.get(&id) {
            Some(closed) if closed.by == case.name => return Ok(None),
            Some(closed) => {
                let on = closed.on.word();
                return Ok(Some(format!("This was answered before, on the {on}.")));
            }
            None => {}
        }
        let amount = |requests: BTreeMap<String, Asked>| Some(requests.get(&id)?.amount);
        let seen = amount(case.seen::<Desk>()?);
        let Some(now) = amount(case.now::<Desk>()?) else {
            return Ok(Some("There is no such request.".to_owned()));
        };
        if seen != Some(now) {
            return Ok(Some(format!("The amount is {now} now.")));
        }
        match says {
            Says::Nothing => {}
            Says::Yes | Says::No => {
                let by = case.name;
                let amount = now;
                let closed = Closed {
                    by,
                    on,
                    amount,
                    says,
                };
                self.closed.insert(id, closed);
            }
        }
        Ok(None)
    }
}

impl Judges<Desk, Signed> for Till {
    fn judge(&mut self, case: &Case<'_, Desk, Signed>) -> Result<Verdict, String> {
        let words = self.refuses(case)?;
        Ok(words.map_or(Verdict::Takes, |words| Verdict::Refuses { words }))
    }
}

/// What the desk says to a device that nobody admitted.
pub const UNKNOWN: &str = "The desk does not know this device yet.";

/// The desk that asks: its store, and the devices that it takes letters from.
#[derive(Clone)]
pub struct Counter {
    pub office: Office<Desk, Signed, Till>,
    admitted: BTreeSet<PublicKey>,
}

/// What a backup of the desk holds. What was paid is not in it, because the bank knows that.
#[derive(Clone, Default)]
pub struct Backup {
    record: Record,
    admitted: BTreeSet<PublicKey>,
}

impl Counter {
    /// The desk as `backup` has it. One that was never made is empty.
    ///
    /// # Errors
    /// The backup is of another program.
    pub fn open(run: Run, till: Till, backup: &Backup) -> Result<Self, String> {
        let writer = writer(run, "desk", KEY.clone(), KEY.public())?;
        let office = Office::<Desk, Signed>::open(&vocabulary()?, writer, DESK, [])?;
        let mut office = office.judging(till);
        office.restore(&backup.record)?;
        let admitted = backup.admitted.clone();
        Ok(Self { office, admitted })
    }

    #[must_use]
    pub fn backup(&self) -> Backup {
        Backup {
            record: self.office.record(),
            admitted: self.admitted.clone(),
        }
    }

    /// Asks for `amount`, for the first time or in place of another one.
    ///
    /// # Errors
    /// The id has no honest print.
    pub fn asks(&mut self, id: &str, amount: i64, at: u64) -> Result<Name, String> {
        self.office.write(&Event::Asks(id.to_owned(), amount), at)
    }

    /// Takes the letters of `machine`, whose key this is, from now on.
    ///
    /// # Errors
    /// Never, for the names of the two devices.
    pub fn admits(&mut self, machine: Machine, key: PublicKey) -> Result<(), String> {
        let actor = Actor::new(machine.word()).map_err(|e| e.to_string())?;
        self.office.admit(&actor, &key);
        self.admitted.insert(key);
        Ok(())
    }

    /// Takes a letter that the device with this key posts, and answers it.
    ///
    /// # Errors
    /// The letter does not read.
    pub fn send(&mut self, key: &PublicKey, body: &str) -> Result<Answer<Text>, String> {
        if !self.admitted.contains(key) {
            return Ok(Answer::Refused {
                status: 403,
                words: UNKNOWN.to_owned(),
            });
        }
        let body = Text::of(self.office.send(&(), body)?.into_bytes());
        Ok(Answer::Done { body })
    }
}

/// The parts of the page.
#[derive(Parts)]
#[store(Shelf<Desk, Signed, Server>)]
#[expect(dead_code, reason = "a struct of parts is never a value")]
pub struct State {
    #[place(shared = "desk")]
    asked: Desk,
    /// The clock of the device, in epoch ms.
    #[place(view)]
    now: Set<u64>,
}

#[derive(FromJson)]
struct Seed {
    machine: Machine,
    /// The public half of the device's key.
    key: String,
    /// The name of this opening of the page.
    run: Run,
    /// The clock of the device, in epoch ms.
    now: u64,
    device: Device,
}

/// How the host opens the page.
#[derive(FromJson)]
#[serde(try_from = "Seed")]
pub struct Opening {
    now: u64,
    shelf: Shelf<Desk, Signed, Server>,
}

impl TryFrom<Seed> for Opening {
    type Error = String;
    fn try_from(seed: Seed) -> Result<Self, String> {
        let key = PublicKey::new(seed.key).map_err(|e| e.to_string())?;
        let writer = writer(seed.run, seed.machine.word(), key.clone(), key)?;
        let mut shelf = Shelf::open(&vocabulary()?, writer, &genesis::<Desk>(DESK)?)?;
        let things = seed.device.things().to_vec();
        shelf.join(&Holder::Device, &Said::Device(Line::Opened { things }))?;
        let now = seed.now;
        Ok(Self { now, shelf })
    }
}

/// What the page asks once.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Ask {
    /// What time it is, after a while.
    Time,
}

viewtree::kinded!(Ask: Time);

#[derive(Debug, Clone)]
pub enum Act {
    Answers(String, Says),
    /// The clock of the device reads this.
    Reads(u64),
}

type Effect = prosopon::Effect<Ask, Never, Never>;

/// The page.
pub struct Answering;

impl Expresses for Answering {
    type State = State;
    type Act = Act;
    type Effect = Effect;
    type Flags = Opening;

    fn page() -> Writing<State, Act, Effect, Opening> {
        Writing {
            init: |opening| (vec![Act::Reads(opening.now)], Vec::new()),
            act,
            view,
            replica: |opening| StateReplica {
                store: opening.shelf.clone(),
                asked: Computes::tab(),
            },
            now: |known| known.now.value,
        }
    }
}

fn act(known: &Known<State>, act: Act) -> (Update<State>, Vec<Effect>) {
    match act {
        Act::Answers(id, says) => {
            let asked = known.asked.value.get(&id);
            // The offer to take it back is all that an answer leaves.
            if asked.is_none_or(|asked| asked.says != Says::Nothing) {
                return (Update::none(), Vec::new());
            }
            let answers = |says| Event::Answers(id.clone(), says);
            let writes = [(answers(says), answers(Says::Nothing))];
            let update = Update::undoable::<StateAsked>("Answered.", writes);
            (update, Vec::new())
        }
        Act::Reads(now) => {
            let ask = Ask::Time;
            (State::now(now), vec![Effect::Timer { ask, after: TICK }])
        }
    }
}

fn view(known: &Known<State>) -> Node<Act> {
    let requests = list(
        &Then(Via::<State, StateAsked>::new(), Each::<Desk>::new()),
        known,
        Answered::of(&known.asked),
        known.now.value,
        "requests",
        "No requests yet.",
        &(),
        |((), id), asked, mark, ()| request(id, asked, mark),
        |((), id)| format!("request-{id}"),
        |((), id), says| Act::Answers(id.clone(), says),
    );
    page("Requests", Back::Nowhere, requests)
}

/// A request, with what the person can answer or what they answered.
fn request(id: &str, asked: &Asked, mark: Mark<'_>) -> Node<Says> {
    let amount = asked.amount.to_string();
    let answered = |words: &str| {
        let title = Title::new(id).facts([amount.clone(), words.to_owned()]);
        item(title).draw(mark)
    };
    match asked.says {
        Says::Yes => answered("You said yes"),
        Says::No => answered("You said no"),
        Says::Nothing => {
            let answers = [("no", "No", Says::No), ("yes", "Yes", Says::Yes)];
            let answers = answers.map(|(key, word, says)| (key, button(word, Go::Act(says))));
            let title = Title::new(id).facts([amount]);
            column([("asks", item(title).draw(mark)), ("answers", row(answers))])
        }
    }
}

/// Only the clock says anything to this page.
fn heard(input: prosopon::Input<Never, Never, Ask, Never>) -> Option<Act> {
    match input {
        prosopon::Input::Answered {
            ask: Ask::Time,
            answer: Answer::Done { body },
        } => {
            let now = std::str::from_utf8(body.bytes()).ok()?;
            Some(Act::Reads(now.parse().ok()?))
        }
        prosopon::Input::Answered {
            answer: Answer::Refused { .. } | Answer::Unreached,
            ..
        }
        | prosopon::Input::Kept { .. }
        | prosopon::Input::Moved { .. } => None,
        prosopon::Input::Context(never)
        | prosopon::Input::Held { ask: never, .. }
        | prosopon::Input::Changed { ask: never, .. }
        | prosopon::Input::Heard { ask: never, .. }
        | prosopon::Input::Opened { ask: never }
        | prosopon::Input::Lost { ask: never } => match never {},
    }
}

impl HostedPage for Answering {
    type Told = prosopon::Effect<Handle, Never, Never>;
    fn told(effect: Effect, ask: impl FnMut(Ask) -> Handle) -> Self::Told {
        effect.map(ask)
    }

    type Input = Wire;
    fn input(input: Wire, ask: impl FnOnce(Handle) -> Option<Ask>) -> Option<Act> {
        input
            .resolve(|h| ask(h).map(prosopon::Slot::<Never, Ask, Never>::Asked))
            .and_then(|i| heard(i.bare()))
    }

    type Reply = Reply<Handle, Handle>;
    fn reply(
        reply: Self::Reply,
        text: Vec<u8>,
        ask: impl FnOnce(Handle) -> Option<Ask>,
    ) -> Option<Act> {
        reply
            .resolve(|h| ask(h).map(prosopon::Slot::<Never, Ask, Never>::Asked))
            .and_then(|r| heard(r.with(text)))
    }
}

#[cfg(target_arch = "wasm32")]
mod browser {
    use prodrome::sign::PublicKey;
    use prosopon_store::run::Run;
    use viewtree::Answer;
    use wasm_bindgen::JsError;
    use wasm_bindgen::prelude::wasm_bindgen;

    use super::{Backup, Counter, Machine, Till};

    fn key(hex: &str) -> Result<PublicKey, JsError> {
        PublicKey::new(hex).map_err(|e| JsError::new(&e.to_string()))
    }

    /// The desk as the page's script holds it. The phone posts the letters.
    #[wasm_bindgen]
    pub struct DeskOffice(Counter);

    /// The desk's answer to a letter, as a server's response has it.
    #[wasm_bindgen(getter_with_clone)]
    pub struct DeskAnswer {
        pub status: u16,
        pub body: String,
    }

    #[wasm_bindgen]
    impl DeskOffice {
        #[wasm_bindgen(constructor)]
        pub fn new(run: &str) -> Result<DeskOffice, JsError> {
            let run: Run = run.parse().map_err(|e: String| JsError::new(&e))?;
            let desk = Counter::open(run, Till::default(), &Backup::default());
            Ok(Self(desk.map_err(|e| JsError::new(&e))?))
        }

        /// Asks for `amount`, for the first time or in place of another one.
        pub fn asks(&mut self, id: &str, amount: i32, at: f64) -> Result<(), JsError> {
            let asks = self.0.asks(id, i64::from(amount), at as u64);
            asks.map(drop).map_err(|e| JsError::new(&e))
        }

        /// Takes the letters of the phone, whose key this is, from now on.
        pub fn admits(&mut self, phone: &str) -> Result<(), JsError> {
            let admits = self.0.admits(Machine::Phone, key(phone)?);
            admits.map_err(|e| JsError::new(&e))
        }

        /// Takes a letter of the phone, whose key this is, and answers it.
        pub fn send(&mut self, phone: &str, body: &str) -> Result<DeskAnswer, JsError> {
            let answer = self.0.send(&key(phone)?, body);
            match answer.map_err(|e| JsError::new(&e))? {
                Answer::Done { body } => Ok(DeskAnswer {
                    status: 200,
                    body: String::from_utf8(body.bytes().to_vec())?,
                }),
                Answer::Refused { status, words } => Ok(DeskAnswer {
                    status,
                    body: words,
                }),
                Answer::Unreached => Err(JsError::new("the desk is in this page")),
            }
        }
    }
}
