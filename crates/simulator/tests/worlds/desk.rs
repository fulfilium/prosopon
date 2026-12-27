//! A desk with requests that each wait for a yes or a no. Ada answers them on a phone, in two tabs, and on a laptop. A
//! yes pays the amount out, and nothing takes a payment back. The desk changes the amount of a request while nobody
//! looks, takes no answer from a device that nobody admitted, and refuses an answer to a request that is closed.
//!
//! It is written over the shelf whose writers sign, because that one has the device among its holders. What that shelf
//! cannot say yet is named in `docs/kept-signed-judged.md`.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

use prodrome::declared::{Datum, Declaration, Declared};
use prodrome::event::{Actor, Envelope, Hash, canonical_envelope};
use prodrome::genesis::{Genesis, mk_genesis};
use prodrome::literal::{Datetime, Value, print_literal};
use prodrome::schema::Schema as _;
use prodrome::sign::{PublicKey, Secret};
use prodrome_json::FromJson;
use prosopon::{Device, Line, Never, Root, Thing};
use prosopon_store::run::Run;
use prosopon_store::shelf::Recorded;
use prosopon_store::signed::{Shelf, Write, Writer, added, person};
use serde::Serialize;
use serde_json::json;
use simulator::{Deed, Frame, Listening, Listens, Mail, Model, Pushed, Request, Served, World};
use viewtree::host::Hosted;
use viewtree::live::{self, Live, Spoken};
use viewtree::replica::{Computes, Folds, Store};
use viewtree::state::{Holder, KnownPart, Part, Update, Writers};
use viewtree::{Answer, Beside, Handle, Node, Parts, Program, Subs, Text, page};

const SCHEMA: &str = "Schema(key='id', events=(\
    Event(name='Answers', fields=(Field(name='id', type=Text()), Field(name='at', type=Instant()), \
    Field(name='actor', type=Text()), Field(name='says', type=Text()))), \
    Event(name='Asks', fields=(Field(name='id', type=Text()), Field(name='at', type=Instant()), \
    Field(name='actor', type=Text()), Field(name='amount', type=Integer())))), registers=(\
    Register(name='amount', order=Discrete(), inflationary=False, writes=(Write(event='Asks', field='amount'),)), \
    Register(name='says', order=Discrete(), inflationary=False, writes=(Write(event='Answers', field='says'),))))";

/// How long an answer can be taken back, in ms.
pub const WAIT: i64 = 10_000;

/// Where a page is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, FromJson)]
pub enum Who {
    Phone,
    /// A second tab of the phone.
    Tab,
    Laptop,
}

pub const PLACES: &[Who] = &[Who::Phone, Who::Tab, Who::Laptop];

impl Who {
    pub const fn device(self) -> Self {
        match self {
            Who::Phone | Who::Tab => Who::Phone,
            Who::Laptop => Who::Laptop,
        }
    }
}

/// An answer to a request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Says {
    Yes,
    No,
    /// What an inverse writes: the only way that the library has today to take an answer back.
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
#[derive(Debug, Clone, PartialEq, Eq)]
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
    /// The shelf is read whole.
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
        Ok(match event {
            Event::Asks(id, amount) => {
                format!("Asks(id='{id}', at={at}, actor='{actor}', amount={amount})")
            }
            Event::Answers(id, says) => {
                let says = says.word();
                format!("Answers(id='{id}', at={at}, actor='{actor}', says='{says}')")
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
fn amount<'w>(of: &str, writes: impl IntoIterator<Item = &'w Write<'w, Declared>>) -> Option<i64> {
    let asks = writes
        .into_iter()
        .filter_map(|write| match Desk::event(write.event)? {
            Event::Asks(id, amount) if id == of => Some((write.event.at(), write.name, amount)),
            Event::Asks(..) | Event::Answers(..) => None,
        });
    asks.max().map(|(.., amount)| amount)
}

impl Folds<Desk> for Shelf<Desk> {
    /// The desk's writes and the answers of admitted devices, and over them the answers of this one.
    fn fold(&self) -> Result<BTreeMap<String, Asked>, String> {
        let root = KEYS.root.public();
        let desk = self.by(&root).map_err(|e| e.to_string())?;
        let own = self.by(self.root()).map_err(|e| e.to_string())?;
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

/// Who signs. A real device keeps its key and signs outside the page; here each page has the key of its device.
struct Keys {
    /// It admits devices.
    root: Secret,
    desk: Secret,
    phone: Secret,
    laptop: Secret,
    start: Genesis,
}

/// To make a key takes some milliseconds, and each letter asks for one.
static KEYS: LazyLock<Keys> = LazyLock::new(|| {
    let [root, desk, phone, laptop] =
        ["a", "b", "c", "d"].map(|seed| Secret::new(&seed.repeat(64)).expect("64 hex digits"));
    let start = mk_genesis("desk", &root.public().as_str()[..32]).expect("a name and a nonce");
    Keys {
        root,
        desk,
        phone,
        laptop,
        start,
    }
});

impl Keys {
    fn of(&self, who: Who) -> &Secret {
        match who.device() {
            Who::Laptop => &self.laptop,
            Who::Phone | Who::Tab => &self.phone,
        }
    }

    /// `root` says that `key` speaks for `name`.
    fn says(&self, root: &Secret, name: &str, key: &Secret) -> Vec<Envelope<Declared>> {
        added(&self.start, root, &[(actor(name), key.public())])
    }

    fn shelf(
        &self,
        run: Run,
        (name, secret, root): (&str, &Secret, PublicKey),
        first: Vec<Envelope<Declared>>,
        others: Vec<PublicKey>,
    ) -> Shelf<Desk> {
        let writer = Writer {
            run,
            actor: actor(name),
            secret: secret.clone(),
            root,
            epoch: 0,
            letter: 64 << 10,
        };
        let vocabulary = Declaration::admit(SCHEMA).unwrap_or_else(|no| panic!("{}", no.detail));
        let desk = self.says(&self.root, "desk", &self.desk);
        let first = first.into_iter().chain(desk);
        let roots = [self.root.public()];
        Shelf::new(vocabulary, writer, self.start.clone(), first, roots, others)
    }

    /// The page's store. It trusts the key of its own device for its own answers, admitted or not.
    fn page(&self, who: Who, run: Run) -> Shelf<Desk> {
        let own = self.of(who);
        self.shelf(
            run,
            ("ada", own, own.public()),
            self.says(own, "ada", own),
            vec![self.desk.public()],
        )
    }

    fn desk(&self, run: Run) -> Shelf<Desk> {
        self.shelf(
            run,
            ("desk", &self.desk, self.root.public()),
            Vec::new(),
            vec![self.phone.public(), self.laptop.public()],
        )
    }
}

fn actor(name: &str) -> Actor {
    Actor::new(name).expect("a name with no space")
}

/// The desk, as a holder of the page's store.
pub fn desk() -> String {
    KEYS.desk.public().as_str().to_owned()
}

#[derive(Parts)]
#[store(Shelf<Desk>)]
#[expect(dead_code, reason = "a struct of parts is never a value")]
pub struct State {
    #[place(shared = "desk")]
    asked: Desk,
}

#[derive(Clone)]
pub struct Page(pub Live<State>);

impl Page {
    pub fn asked(&self) -> &KnownPart<Desk> {
        &self.0.known().expect("the shelf reads").asked
    }

    pub fn says(&self, id: &str) -> Option<Says> {
        self.asked().value.get(id).map(|asked| asked.says)
    }
}

#[derive(Debug, Clone)]
pub enum Msg {
    Answers(&'static str, Says, u64),
    TakesBack(u64),
    Heard(Spoken<Line>),
}

#[derive(FromJson)]
pub struct Opening {
    who: Who,
    run: Run,
    device: Device,
}

/// What to say to a holder of the store.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(transparent)]
pub struct Sub(live::Source<Vec<Root>>);

pub struct Answering;

impl Program for Answering {
    type Model = Page;
    type Msg = Msg;
    type Effect = Never;
    type Flags = Opening;
    type Slot = live::Slot;
    type Sub = Sub;

    fn init(Opening { who, run, device }: Opening) -> (Page, Vec<Never>) {
        let mut page = Live::start(StateReplica {
            store: KEYS.page(who, run),
            asked: Computes::tab(),
        });
        let things = device.things().to_vec();
        let opened = live::Heard::Took(Line::Opened { things });
        page.step(live::Msg::Heard(Spoken::Device(opened)));
        (Page(page), Vec::new())
    }

    fn update(page: &mut Page, msg: Msg) -> Vec<Never> {
        match msg {
            // An answer that stands has no controls, only the offer to take it back.
            Msg::Answers(id, says, at) if page.says(id) == Some(Says::Nothing) => {
                let answers = |says| Event::Answers(id.to_owned(), says);
                let writes = [(answers(says), answers(Says::Nothing))];
                let update = Update::undoable::<StateAsked>("Answered.", writes);
                page.0.step(live::Msg::Write(update, at));
            }
            Msg::Answers(..) => {}
            Msg::TakesBack(at) => page.0.step(live::Msg::Undo(at)),
            Msg::Heard(spoken) => page.0.step(live::Msg::Heard(spoken)),
        }
        Vec::new()
    }

    fn view(page: &Page) -> Node<Msg> {
        components::label(format!("{:?}", page.asked().value))
    }

    fn subscriptions(page: &Page) -> Subs<live::Slot, Sub> {
        page.0.sources().map(|slot| slot, Sub)
    }
}

impl Hosted for Answering {
    type Told = Never;
    fn told(effect: Never, _: impl FnMut(live::Slot) -> Handle) -> Never {
        effect
    }

    type Input = page::Input<prosopon::Input<Never, Handle, Handle, Handle, Beside>>;
    fn input(input: Self::Input, ask: impl FnOnce(Handle) -> Option<live::Slot>) -> Option<Msg> {
        let (handle, heard) = input.heard().ok()?;
        ask(handle)?.hears(heard).map(Msg::Heard)
    }

    type Reply = page::Reply<viewtree::node::Never>;
    fn reply(
        reply: Self::Reply,
        text: Vec<u8>,
        ask: impl FnOnce(Handle) -> Option<live::Slot>,
    ) -> Option<Msg> {
        match reply.stored() {
            Ok((handle, _)) => ask(handle)?.hears(live::Heard::read(&text)).map(Msg::Heard),
            Err(never) => match never {},
        }
    }
}

impl Listening for Sub {
    type Local = Never;
    type Key = Never;
    type From = Who;
    type Way = ();

    fn source(self) -> Listens<Never, Never, Who, ()> {
        Listens::Store {
            source: self.0,
            way: (),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Do {
    /// Ada answers this request, when the clock of the device reads this. The clock jumps as the schedule says.
    Answers(&'static str, Says, u64),
    /// Ada takes back what this page answered last, if it still offers that.
    TakesBack(u64),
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
}

/// What the desk did about a request that is closed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Closed {
    /// The answer that closed it.
    pub by: Hash,
    pub amount: i64,
    pub says: Says,
}

/// The server. The store, what it refused and the devices are in a backup, and what was paid out is not: the bank knows
/// it.
#[derive(Clone)]
pub struct Server {
    shelf: Shelf<Desk>,
    runs: u8,
    admitted: BTreeSet<Who>,
    saved: Backup,
    pub closed: BTreeMap<String, Closed>,
    /// The answers that the desk refused, and why. No page hears of them today.
    pub refused: BTreeMap<Hash, String>,
}

/// What a backup of the desk holds. One that was never made is empty.
#[derive(Clone, Default)]
struct Backup {
    things: Vec<Thing>,
    admitted: BTreeSet<Who>,
    refused: BTreeMap<Hash, String>,
}

/// The shelf of the desk's run of this number, over `things`.
fn begin(run: u8, things: Vec<Thing>) -> Shelf<Desk> {
    let mut shelf = KEYS.desk(Run::from([run; 32]));
    let opened = Line::Opened { things };
    shelf
        .join(&Holder::Device, &opened)
        .expect("the desk reads its store");
    shelf
}

fn frame(roots: &[Root]) -> Option<Frame> {
    let words = letter(roots)?;
    let id = String::new();
    Some(Frame { id, words })
}

fn letter(roots: &[Root]) -> Option<String> {
    let things: Vec<&Thing> = roots.iter().map(|root| &root.thing).collect();
    (!things.is_empty()).then(|| json!(things).to_string())
}

impl Server {
    pub fn new() -> Self {
        Self {
            shelf: begin(255, Vec::new()),
            runs: 255,
            admitted: BTreeSet::new(),
            saved: Backup::default(),
            closed: BTreeMap::new(),
            refused: BTreeMap::new(),
        }
    }

    pub fn holds(&self, name: &Hash) -> bool {
        self.shelf.held().holds(name)
    }

    /// The amount that the desk asks for now.
    pub fn amount(&self, id: &str) -> Option<i64> {
        let writes = self.shelf.by(self.shelf.root());
        amount(id, &writes.expect("the desk reads its store"))
    }

    /// Judges each answer that was not judged. An answer counts over what its writer saw, which is what it rests on. One
    /// that rests on a refused answer is refused in the same words.
    fn judge(&mut self) {
        let writes = self
            .shelf
            .by(self.shelf.root())
            .expect("the desk reads its store");
        let held = self.shelf.held();
        for write in &writes {
            let Some(Event::Answers(id, says)) = Desk::event(write.event) else {
                continue;
            };
            if self.refused.contains_key(&write.name) {
                continue;
            }
            let Some(Envelope::Change(change)) = held.get(&write.name) else {
                continue;
            };
            let seen = held.closure(change.deps.iter().copied());
            let under = self.refused.iter().find(|(name, _)| seen.contains(name));
            let under = under.map(|(_, words)| words.clone());
            let seen = amount(
                &id,
                writes.iter().filter(|write| seen.contains(&write.name)),
            );
            let refused = match (self.closed.get(&id), amount(&id, &writes)) {
                (Some(closed), _) if closed.by == write.name => continue,
                _ if let Some(words) = under => words,
                (Some(_), _) => "This request was answered before.".to_owned(),
                (None, Some(now)) if seen == Some(now) => {
                    let by = write.name;
                    let amount = now;
                    self.closed.insert(id, Closed { by, amount, says });
                    continue;
                }
                (None, Some(now)) => format!("The amount is {now} now."),
                (None, None) => "There is no such request.".to_owned(),
            };
            self.refused.insert(write.name, refused);
        }
    }

    /// What the desk has to say to each page.
    fn says(&mut self) -> Vec<Pushed<Who, Who>> {
        let mut pushed = Vec::new();
        for device in [Who::Phone, Who::Laptop] {
            let to = person(&KEYS.of(device).public());
            let mut letters = self.shelf.letters().expect("the desk reads its store");
            let letter = letters.remove(&to).unwrap_or_default();
            let things = letter.iter().map(|root| root.thing.clone()).collect();
            self.shelf
                .join(&to, &Line::Took { things })
                .expect("a letter of its own");
            let pages = PLACES.iter().filter(|who| who.device() == device);
            pushed.extend(frame(&letter).into_iter().flat_map(|frame| {
                pages.clone().map(move |&to| Pushed {
                    to,
                    from: to,
                    frame: frame.clone(),
                })
            }));
        }
        pushed
    }
}

impl World for Server {
    type Page = Answering;
    type Hears = Sub;
    type Who = Who;
    type Act = Do;
    type Event = Happen;

    fn flags(&self, who: Who, held: &Device, _: i64, nth: usize) -> String {
        json!({ "who": who, "run": format!("{nth:064x}"), "device": held }).to_string()
    }

    fn acts(&self, _: Who, act: &Do) -> Vec<Deed<Msg, Never>> {
        vec![match *act {
            Do::Answers(id, says, at) => Deed::Tells(Msg::Answers(id, says, at)),
            Do::TakesBack(at) => Deed::Tells(Msg::TakesBack(at)),
        }]
    }

    fn device(&self, who: Who) -> Who {
        who.device()
    }

    fn mail(&self, who: Who, _: &str, (): &()) -> Mail<Who> {
        Mail {
            to: who,
            from: who,
            after: String::new(),
        }
    }

    fn serve(&mut self, who: Who, _: i64, request: Request<Never, Never, Who>) -> Served<Who, Who> {
        let words = match request {
            Request::Letter { words, .. } => words,
            Request::Post { body: never, .. } | Request::Own(never) => match never {},
        };
        if !self.admitted.contains(&who.device()) {
            return Served {
                answer: Answer::Refused {
                    status: 403,
                    words: "The desk does not know this device yet.".to_owned(),
                },
                pushed: Vec::new(),
            };
        }
        let things = prodrome_json::from_str(&words).expect("a letter is things");
        let from = person(&KEYS.of(who).public());
        self.shelf
            .join(&from, &Line::Heard { things })
            .expect("a letter that reads");
        self.judge();
        Served {
            answer: Answer::Done {
                body: Text::printed(&()),
            },
            pushed: self.says(),
        }
    }

    fn happens(&mut self, now: i64, happens: Happen) -> Vec<Pushed<Who, Who>> {
        match happens {
            Happen::Asks(id, amount) => {
                let asks = Event::Asks(id.to_owned(), amount);
                let at = u64::try_from(now).expect("a schedule is after 1970");
                self.shelf.seal(&asks, at).expect("a sum of money");
            }
            Happen::Admits(who) => {
                self.admitted.insert(who.device());
                let known = KEYS.says(&KEYS.root, "ada", KEYS.of(who));
                let things = known
                    .iter()
                    .map(|object| Thing::from(canonical_envelope(object)))
                    .collect();
                self.shelf
                    .join(&Holder::Device, &Line::Heard { things })
                    .expect("the desk reads its store");
                self.judge();
            }
            Happen::Saves => {
                let mut letters = self.shelf.letters().expect("the desk reads its store");
                let whole = letters.remove(&Holder::Device).unwrap_or_default();
                let things = whole.into_iter().map(|root| root.thing).collect();
                self.saved = Backup {
                    things,
                    admitted: self.admitted.clone(),
                    refused: self.refused.clone(),
                };
            }
            Happen::Restores => {
                let saved = self.saved.clone();
                self.runs -= 1;
                self.shelf = begin(self.runs, saved.things);
                self.admitted = saved.admitted;
                self.refused = saved.refused;
                self.judge();
            }
        }
        self.says()
    }

    /// A line that opens begins with all that the page may lack.
    fn missed(&self, _: Who, from: &Who, _: &str) -> Vec<Frame> {
        let mut asked = self.shelf.clone();
        let to = person(&KEYS.of(*from).public());
        let opened = Line::Opened { things: Vec::new() };
        asked.join(&to, &opened).expect("nothing was said");
        let mut letters = asked.letters().expect("the desk reads its store");
        frame(&letters.remove(&to).unwrap_or_default())
            .into_iter()
            .collect()
    }
}

/// What the page of a model shows, by request.
pub fn shown(page: &Model<Server>) -> &BTreeMap<String, Asked> {
    &page.asked().value
}
