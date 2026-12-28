mod line;

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use prosopon::{Asks, Device, Effect, Input, Keeping, Root, Sub, Thing, Unsigned};
use viewtree::asks::Handle;
use viewtree::gap::Unkept;
use viewtree::host::Host;
use viewtree::state::Holder;
use viewtree::{Answer, News, Path, SubPatch, Text, Whose};

pub(crate) use self::line::Hears;
use self::line::Posted;
use crate::moves::{Deed, Move, Parcel};
use crate::page::{Asked, Line, OfHolder, Page, Source, Step, Told, printed, spelled};
use crate::store::{Known, Replace, Sight, Store};
use crate::world::{
    Body, Frame, From, Key, Listens, Local, Model, MoveOf, Own, Pushed, Request, Served, World,
};

/// When every run begins, in epoch ms.
const BEGINS: i64 = 1_800_000_000_000;

/// Between two animation frames, in ms.
const FRAME: i64 = 16;

/// How long [`System::settle`] lets a system run, in ms.
const CALM: i64 = 60_000;

/// How many parcels may arrive, or alarms ring, or turns follow a move, before the clock moves on.
const RESTLESS: usize = 10_000;

/// # Panics
/// `count` of `what` came one after the other at one instant, so this never ends.
fn ends(count: usize, what: &str) {
    assert!(count < RESTLESS, "{count} {what} and no time passed");
}

/// A server, its places and their devices, what is on its way between them, and the time.
pub struct System<W: World> {
    world: W,
    now: i64,
    places: BTreeMap<W::Who, Place<W>>,
    devices: BTreeMap<W::Who, Store>,
    /// By when each rings, and then by which was set first.
    alarms: BTreeMap<(i64, usize), Alarm<W::Who>>,
    /// How many pages were opened.
    opened: usize,
    /// How many alarms and listeners of a server of record were ever set.
    set: usize,
    /// What pages are to be told, each after the turn it came from.
    mail: VecDeque<(W::Who, Word)>,
}

struct Place<W: World> {
    page: Shown<W>,
    link: Link,
    /// The requests on their way, the oldest first.
    up: VecDeque<Sent<W>>,
    /// The answers on their way, the oldest first.
    back: VecDeque<(Waits, Answer)>,
    down: VecDeque<Coming>,
    /// What the device is to do, the oldest first.
    writes: VecDeque<Write>,
    log: Vec<Line>,
}

enum Shown<W: World> {
    Open(Box<Open<W>>),
    Closed,
}

struct Open<W: World> {
    page: Page<W>,
    view: View,
    device: Sight,
    /// What the device held when the page was opened.
    held: Vec<Thing>,
    listeners: BTreeMap<Handle, Listener<W>>,
    lines: BTreeMap<Holder, line::Line<From<W>>>,
}

enum Listener<W: World> {
    Hold {
        path: String,
        /// What was sent of it last, or what it read when the page began to listen.
        last: Answer,
    },
    Watch {
        local: Local<W>,
        last: Answer,
    },
    Stream {
        from: From<W>,
        /// The last id its server gave, which the program is told with each frame.
        last: String,
        /// The last id its server gave since the browser made the connection. The browser sends it when it connects
        /// again by itself. One that was given up is made anew, and does not say what was heard before.
        since: String,
    },
    Device(Known),
    Keys(BTreeSet<Key<W>>),
    /// What the page says to this holder of its store.
    Line(Holder),
    /// What the page says to a server of record. `nth` is its number among all of them: an answer to an earlier one says
    /// nothing to it.
    Record {
        nth: usize,
        to: From<W>,
        words: String,
    },
    /// The offer to undo.
    Undo,
    /// A write that waits before it goes out, for so many milliseconds once the page is in view.
    Waits(u32),
}

/// Whether the person has the page in front of them.
#[derive(Clone, Copy)]
enum View {
    Front,
    Hidden,
}

#[derive(Clone, Copy)]
enum Link {
    Joined,
    Cut,
}

/// A request, and what waits for its answer.
struct Sent<W: World> {
    waits: Waits,
    wants: Wants<W>,
}

enum Waits {
    /// The page, under these asks: none for a copy, and none once the page is closed.
    Asks(Vec<Handle>),
    /// The line to this holder, for the letter that went out in the opening of this number.
    Letter { holder: Holder, opening: usize },
    /// What the page says to a server of record, by its number.
    Record { ask: Handle, nth: usize },
}

impl Waits {
    const NOBODY: Self = Self::Asks(Vec::new());
}

/// What a page that sees its device asked of it, and what waits for the answer.
enum Write {
    Keep {
        roots: Vec<Root>,
        asker: Asker,
    },
    /// Ends waits, once the roots of the same letter are kept or are not, as `word` says.
    Replace {
        replaces: Vec<Replace>,
        unsigned: Vec<Unsigned>,
        opening: usize,
        word: Posted,
    },
    /// Signs what the page gave it with the roots of a letter, once those are kept or are not. A page that closes before
    /// that leaves its writes without a signature.
    Sign {
        unsigned: Vec<Unsigned>,
        opening: usize,
        word: Posted,
    },
    Forget {
        ask: Handle,
    },
}

enum Asker {
    Program(Handle),
    /// The line to the device, for the letter that went out in the opening of this number.
    Line {
        opening: usize,
        replaces: Vec<Replace>,
        unsigned: Vec<Unsigned>,
    },
}

#[derive(Clone)]
enum Wants<W: World> {
    Read(String),
    Serve(Request<Body<W>, Own<W>, From<W>>),
}

/// What comes down, and what hears it.
#[derive(Clone)]
enum Coming {
    Frame(Handle, Frame),
    /// What a held path reads now.
    Reading(Handle, Answer),
    /// A frame on the line to this holder.
    Letter(Holder, Frame),
}

enum Word {
    Told(Told),
    /// For the line to this holder, which tells the page what comes of it.
    Line(Holder, Hears),
    /// The set the page's device kept was forgotten, so the page starts again.
    Restart,
}

struct Alarm<Who> {
    who: Who,
    ask: Handle,
    ring: Ring,
}

enum Ring {
    Once,
    EachFrame,
    /// The network is worth another try.
    Online,
    /// A server of record is asked again.
    Record,
    /// The time to take a write back is over.
    Waited,
}

/// What the browser makes of a server's answer: one with a status of 500 or more is no verdict.
fn heard(answer: Answer) -> Answer {
    match answer {
        Answer::Refused { status: 500.., .. } => Answer::Unreached,
        answer @ (Answer::Done { .. } | Answer::Refused { .. } | Answer::Unreached) => answer,
    }
}

impl<W: World> Place<W> {
    const fn new() -> Self {
        Self {
            page: Shown::Closed,
            link: Link::Joined,
            up: VecDeque::new(),
            back: VecDeque::new(),
            down: VecDeque::new(),
            writes: VecDeque::new(),
            log: Vec::new(),
        }
    }

    fn open(&mut self) -> Option<(&mut Open<W>, &mut Vec<Line>)> {
        match &mut self.page {
            Shown::Open(open) => Some((open, &mut self.log)),
            Shown::Closed => None,
        }
    }

    fn listeners(&mut self) -> impl Iterator<Item = (Handle, &mut Listener<W>)> {
        self.open()
            .into_iter()
            .flat_map(|(open, _)| &mut open.listeners)
            .map(|(ask, listener)| (*ask, listener))
    }
}

impl<W: World> System<W> {
    /// `world`'s server with every page closed and nothing on any device.
    pub fn new(world: W) -> Self {
        Self {
            world,
            now: BEGINS,
            places: BTreeMap::new(),
            devices: BTreeMap::new(),
            alarms: BTreeMap::new(),
            opened: 0,
            set: 0,
            mail: VecDeque::new(),
        }
    }

    /// The system after `schedule`: a left fold, so running two schedules is running the one that appends them.
    #[must_use]
    pub fn run(self, schedule: impl IntoIterator<Item = MoveOf<W>>) -> Self {
        schedule.into_iter().fold(self, Self::after)
    }

    /// The system after one minute in which every connection is there and everything arrives as soon as it is sent.
    /// Timers ring in it at their time, so a page that shows a clock settles as well.
    ///
    /// # Panics
    /// Something was always on its way, as when each answer makes the program ask again at once.
    #[must_use]
    pub fn settle(self) -> Self {
        let whos = self.places();
        let mut system = self.run(whos.into_iter().map(Move::Back));
        let end = system.now + CALM;
        let mut since = 0;
        loop {
            let arrives = system.on_their_way().next();
            if let Some(parcel) = arrives {
                ends(since, "parcels arrived");
                since += 1;
                system = system.after(Move::Arrive(parcel));
            } else if system.now < end {
                let rings = system.alarms.first_key_value().map(|((at, _), _)| *at);
                since = 0;
                system.wait(rings.map_or(end, |at| at.min(end)));
                system.read_mail();
            } else {
                return system;
            }
        }
    }

    /// Every place that anything ever happened at.
    pub(crate) fn places(&self) -> Vec<W::Who> {
        self.places.keys().copied().collect()
    }

    /// The parcels that can arrive now.
    pub fn on_their_way(&self) -> impl Iterator<Item = Parcel<W::Who>> {
        self.places.iter().flat_map(|(&who, place)| {
            let requests = (0..place.up.len()).map(move |n| Parcel::Request(who, n));
            let answers = (0..place.back.len()).map(move |n| Parcel::Answer(who, n));
            let frame = place.down.front().map(|_| Parcel::Frame(who));
            let write = place.writes.front().map(|_| Parcel::Keep(who));
            requests.chain(answers).chain(frame).chain(write)
        })
    }

    /// The open pages, each with what its program knows.
    pub fn pages(&self) -> impl Iterator<Item = (W::Who, &Model<W>)> {
        self.places
            .iter()
            .filter_map(|(&who, place)| match &place.page {
                Shown::Open(open) => Some((who, open.page.model())),
                Shown::Closed => None,
            })
    }

    /// What the program of `who`'s page knows.
    ///
    /// # Panics
    /// The page is closed.
    #[must_use]
    pub fn model(&self, who: W::Who) -> &Model<W> {
        self.page(who).model()
    }

    /// The model the lists of `who`'s page are a view of. It is [`System::model`] except while something waits for
    /// the person.
    ///
    /// # Panics
    /// The page is closed.
    #[must_use]
    pub fn seen(&self, who: W::Who) -> &Model<W> {
        self.page(who).seen()
    }

    /// What `who`'s page tells its reader of what they cannot see.
    ///
    /// # Panics
    /// The page is closed.
    #[must_use]
    pub fn news(&self, who: W::Who) -> News {
        self.page(who).news()
    }

    /// The rows `who`'s page draws, in document order, each by its keys. [`Move::Look`] counts these.
    ///
    /// # Panics
    /// The page is closed.
    #[must_use]
    pub fn rows(&self, who: W::Who) -> Vec<Path> {
        self.page(who).rows().into_iter().map(|row| row.1).collect()
    }

    /// Whether the write of `who`'s page that reaches the device next holds something the person wrote.
    pub(crate) fn writes_own(&self, who: W::Who) -> bool {
        let next = self.places.get(&who).and_then(|place| place.writes.front());
        match next {
            Some(Write::Keep { roots, .. }) => roots.iter().any(|root| root.whose == Whose::Person),
            Some(Write::Replace { .. } | Write::Forget { .. }) => true,
            // Its page hears the signatures, and nothing on it changes by them.
            Some(Write::Sign { .. }) | None => false,
        }
    }

    pub(crate) fn page(&self, who: W::Who) -> &Host<W::Page> {
        match self.places.get(&who).map(|place| &place.page) {
            Some(Shown::Open(open)) => open.page.host(),
            Some(Shown::Closed) | None => panic!("the page of {who:?} is closed"),
        }
    }

    /// All that happened at the place of `who`, over every page that was open there.
    #[must_use]
    pub fn log(&self, who: W::Who) -> &[Line] {
        self.places.get(&who).map_or(&[], |place| &place.log)
    }

    /// What a page of `who` that opened now would be given of its device.
    #[must_use]
    pub fn held(&self, who: W::Who) -> Device {
        self.devices
            .get(&self.world.device(who))
            .map_or_else(|| Store::new().held(), Store::held)
    }

    /// The things of its device that the open page of `who` may see. It sees none if the device was barred to it when it
    /// opened; a device that is barred later still shows it what it holds.
    #[must_use]
    pub fn things(&self, who: W::Who) -> Vec<Thing> {
        let sees = |place: &Place<W>| match &place.page {
            Shown::Open(open) => matches!(open.device, Sight::Sees(_)),
            Shown::Closed => false,
        };
        self.devices
            .get(&self.world.device(who))
            .filter(|_| self.places.get(&who).is_some_and(sees))
            .map_or_else(Vec::new, Store::things)
    }

    /// The host of `who` has the device keep these before it opens a page, and says whether it did.
    pub fn host_keeps(&mut self, who: W::Who, roots: &[Root]) -> Keeping {
        self.device(who).keep(roots)
    }

    /// The time, in epoch ms.
    pub fn now(&self) -> i64 {
        self.now
    }

    /// The server's state.
    pub fn world(&self) -> &W {
        &self.world
    }

    fn after(mut self, happens: MoveOf<W>) -> Self {
        match happens {
            Move::Act(who, act) => self.act(who, &act),
            Move::Happens(event) => {
                let pushed = self.world.happens(self.now, event);
                self.push(pushed);
            }
            Move::Arrive(parcel) => self.arrive(parcel),
            Move::Again(parcel) => self.again(parcel),
            Move::Lose(parcel) => self.lose(parcel),
            Move::Cut(who) => self.cut(who),
            Move::Back(who) => {
                if let Link::Cut = self.place(who).link {
                    self.place(who).link = Link::Joined;
                    self.online(who);
                    self.connect(who);
                }
            }
            Move::Wait(ms) => self.wait(self.now + i64::from(ms)),
            Move::Open(who) => self.start(who),
            Move::Close(who) => {
                if let Some((_, log)) = self.place(who).open() {
                    log.push(Line::Closed);
                    self.leave(who);
                }
            }
            Move::Hide(who) => self.turns(who, View::Hidden),
            Move::Show(who) => self.turns(who, View::Front),
            Move::Device(who, keeping) => self.device(who).keeping = keeping,
            Move::Look(who, rows) => {
                if let Some((open, log)) = self.place(who).open() {
                    let step = open.page.look(&rows, log);
                    self.perform(who, step);
                }
            }
            Move::Apply(who) => {
                if let Some((open, log)) = self.place(who).open() {
                    let step = open.page.apply(log);
                    self.perform(who, step);
                }
            }
        }
        self.read_mail();
        self.ring(self.now);
        self
    }

    fn place(&mut self, who: W::Who) -> &mut Place<W> {
        self.places.entry(who).or_insert_with(Place::new)
    }

    fn listener(&mut self, who: W::Who, ask: Handle) -> Option<&mut Listener<W>> {
        let (open, _) = self.place(who).open()?;
        open.listeners.get_mut(&ask)
    }

    fn device(&mut self, who: W::Who) -> &mut Store {
        let whose = self.world.device(who);
        self.devices.entry(whose).or_insert_with(Store::new)
    }

    fn tell(&mut self, who: W::Who, told: Told) {
        self.mail.push_back((who, Word::Told(told)));
    }

    /// Tells each page what waits for it, and does what it asks then.
    fn read_mail(&mut self) {
        let mut turns = 0;
        while let Some((who, mail)) = self.mail.pop_front() {
            ends(turns, "turns followed");
            turns += 1;
            match mail {
                Word::Told(told) => self.hand(who, told),
                Word::Line(holder, hears) => self.hears(who, &holder, hears),
                Word::Restart => self.start(who),
            }
        }
    }

    /// Tells the page of `who` now, and does what it asks then.
    fn hand(&mut self, who: W::Who, told: Told) {
        if let Some((open, log)) = self.place(who).open() {
            let step = open.page.tell(told, log);
            self.perform(who, step);
        }
    }

    fn act(&mut self, who: W::Who, act: &W::Act) {
        for deed in self.world.acts(who, act) {
            let Some((open, log)) = self.place(who).open() else {
                return;
            };
            match deed {
                Deed::Tells(msg) => {
                    let step = open.page.act(msg, log);
                    self.perform(who, step);
                }
                Deed::Goes(hash) => self.tell(who, Told::Input(Input::Moved { hash })),
                Deed::Undoes => {
                    let offers = |(_, listener): &(Handle, &mut Listener<W>)| {
                        matches!(listener, Listener::Undo | Listener::Waits(_))
                    };
                    let offer = self.place(who).listeners().filter(offers).last();
                    if let Some(ask) = offer.map(|(ask, _)| ask) {
                        self.tell(who, Told::Holder(OfHolder::Undo { ask }));
                    }
                }
                Deed::Presses(key) => {
                    let frame = spelled(&key);
                    let hear: Vec<_> = self
                        .place(who)
                        .listeners()
                        .filter(|(_, listener)| {
                            matches!(listener, Listener::Keys(keys) if keys.contains(&key))
                        })
                        .map(|(ask, _)| ask)
                        .collect();
                    for ask in hear {
                        self.tell(
                            who,
                            Told::Input(Input::Heard {
                                ask,
                                frame: frame.clone(),
                                id: String::new(),
                                at: None,
                                whose: Whose::Person,
                            }),
                        );
                    }
                }
            }
            self.read_mail();
        }
    }

    /// Takes `parcel` where it goes, if it is on its way.
    fn arrive(&mut self, parcel: Parcel<W::Who>) {
        match parcel {
            Parcel::Request(who, n) => {
                if let Some(sent) = self.place(who).up.remove(n) {
                    self.serve(who, sent);
                }
            }
            Parcel::Answer(who, n) => {
                if let Some((waits, answer)) = self.place(who).back.remove(n) {
                    self.answer(who, waits, &answer);
                }
            }
            Parcel::Frame(who) => {
                if let Some(coming) = self.place(who).down.pop_front() {
                    self.comes(who, coming);
                }
            }
            Parcel::Keep(who) => {
                if let Some(write) = self.place(who).writes.pop_front() {
                    self.write(who, write);
                }
            }
        }
    }

    /// Takes a copy of `parcel` where it goes. A browser takes one answer to a request: that of the request which stays
    /// on its way.
    fn again(&mut self, parcel: Parcel<W::Who>) {
        match parcel {
            Parcel::Request(who, n) => {
                if let Some(sent) = self.place(who).up.get(n) {
                    let copy = Sent {
                        waits: Waits::NOBODY,
                        wants: sent.wants.clone(),
                    };
                    self.serve(who, copy);
                }
            }
            Parcel::Answer(..) | Parcel::Keep(_) => self.arrive(parcel),
            Parcel::Frame(who) => {
                if let Some(coming) = self.place(who).down.front().cloned() {
                    self.comes(who, coming);
                }
            }
        }
    }

    fn serve(&mut self, who: W::Who, Sent { waits, wants }: Sent<W>) {
        let answer = match wants {
            Wants::Read(path) => self.world.read(who, &path),
            Wants::Serve(request) => {
                let Served { answer, pushed } = self.world.serve(who, self.now, request);
                self.push(pushed);
                answer
            }
        };
        let awaited = match &waits {
            Waits::Asks(asks) => !asks.is_empty(),
            Waits::Letter { .. } | Waits::Record { .. } => true,
        };
        if awaited {
            self.place(who).back.push_back((waits, heard(answer)));
        }
    }

    /// Sends what the server pushes once it changed, and what the held paths read since.
    fn push(&mut self, pushed: Vec<Pushed<W::Who, From<W>>>) {
        for push in pushed {
            // Nobody hears it where no page was ever open.
            let Some(place) = self.places.get_mut(&push.to) else {
                continue;
            };
            let streams = place.listeners().filter(|(_, listener)| {
                matches!(listener, Listener::Stream { from, .. } if *from == push.from)
            });
            let frame = |(ask, _)| Coming::Frame(ask, push.frame.clone());
            let mut coming: Vec<_> = streams.map(frame).collect();
            if let Some((open, _)) = place.open() {
                let lines = line::lines(open, |line| line.listens_to(&push.from));
                let letter = |holder| Coming::Letter(holder, push.frame.clone());
                coming.extend(lines.into_iter().map(letter));
            }
            if let Link::Joined = place.link {
                place.down.extend(coming);
            }
        }
        self.look_at_the_server();
    }

    /// Sends each held path that reads otherwise than when it was last sent.
    fn look_at_the_server(&mut self) {
        for (&who, place) in &mut self.places {
            let (Link::Joined, Shown::Open(open)) = (place.link, &mut place.page) else {
                continue;
            };
            for (&ask, listener) in &mut open.listeners {
                if let Listener::Hold { path, last } = listener {
                    let now = heard(self.world.read(who, path));
                    if *last != now {
                        last.clone_from(&now);
                        place.down.push_back(Coming::Reading(ask, now));
                    }
                }
            }
        }
    }

    fn answer(&mut self, who: W::Who, waits: Waits, answer: &Answer) {
        match waits {
            Waits::Asks(asks) => {
                for ask in asks {
                    self.tell(who, Told::answered(ask, answer.clone()));
                }
            }
            Waits::Letter { holder, opening } => {
                let word = match answer {
                    Answer::Done { .. } => Posted::Done,
                    Answer::Refused { words, .. } => Posted::Refused(words.clone()),
                    Answer::Unreached => Posted::Unreached,
                };
                self.tells_line(who, &holder, Hears::Posted { opening, word });
            }
            Waits::Record { ask, nth } => self.recorded(who, ask, nth, answer),
        }
    }

    /// Posts what the page of `who` says to a server of record, if `ask` still says it.
    fn posts(&mut self, who: W::Who, ask: Handle) {
        let Some(Listener::Record { nth, to, words }) = self.listener(who, ask) else {
            return;
        };
        let waits = Waits::Record { ask, nth: *nth };
        let letter = Request::Letter {
            to: to.clone(),
            words: words.clone(),
        };
        self.send(who, waits, Wants::Serve(letter));
    }

    /// Tells the page of `who` what a server of record answered, if `ask` still says what it answers to. Only after an
    /// answer that is no refusal is it asked again.
    fn recorded(&mut self, who: W::Who, ask: Handle, of: usize, answer: &Answer) {
        let says = self.listener(who, ask);
        if !says.is_some_and(|says| matches!(says, Listener::Record { nth, .. } if *nth == of)) {
            return;
        }
        let told = match answer {
            Answer::Done { body } => {
                let ring = Ring::Record;
                self.alarm(self.now + line::TRIES, Alarm { who, ask, ring });
                Told::Stored {
                    ask,
                    at: self.now,
                    whose: Whose::Outside,
                    body: body.clone(),
                }
            }
            Answer::Refused { words, .. } => Told::Holder(OfHolder::Refused {
                ask,
                words: words.clone(),
            }),
            Answer::Unreached => Told::Holder(OfHolder::Unreached { ask }),
        };
        self.tell(who, told);
    }

    fn comes(&mut self, who: W::Who, coming: Coming) {
        let told = match coming {
            Coming::Letter(holder, frame) => return self.brings(who, &holder, &frame),
            Coming::Reading(ask, answer) => Told::held(ask, answer),
            Coming::Frame(ask, Frame { id, words }) => {
                let id = match self.listener(who, ask) {
                    // An event without an id leaves the last one standing, as an `EventSource` has it.
                    Some(Listener::Stream { last, since, .. }) => {
                        if !id.is_empty() {
                            since.clone_from(&id);
                            *last = id;
                        }
                        last.clone()
                    }
                    Some(
                        Listener::Hold { .. }
                        | Listener::Watch { .. }
                        | Listener::Device(_)
                        | Listener::Keys(_)
                        | Listener::Line(_)
                        | Listener::Record { .. }
                        | Listener::Undo
                        | Listener::Waits(_),
                    )
                    | None => return,
                };
                Told::Input(Input::Heard {
                    ask,
                    frame: words,
                    id,
                    at: None,
                    whose: Whose::Outside,
                })
            }
        };
        self.tell(who, told);
    }

    fn lose(&mut self, parcel: Parcel<W::Who>) {
        match parcel {
            Parcel::Request(who, n) => {
                if let Some(Sent { waits, .. }) = self.place(who).up.remove(n) {
                    self.answer(who, waits, &Answer::Unreached);
                }
            }
            Parcel::Answer(who, n) => {
                if let Some((waits, _)) = self.place(who).back.remove(n) {
                    self.answer(who, waits, &Answer::Unreached);
                }
            }
            Parcel::Frame(who) => {
                if !self.place(who).down.is_empty() {
                    self.connect(who);
                }
            }
            Parcel::Keep(who) => {
                let place = self.place(who);
                if let Shown::Closed = place.page {
                    place.writes.pop_front();
                }
            }
        }
    }

    fn cut(&mut self, who: W::Who) {
        let place = self.place(who);
        if let Link::Cut = place.link {
            return;
        }
        place.link = Link::Cut;
        place.down.clear();
        let up = std::mem::take(&mut place.up)
            .into_iter()
            .map(|sent| sent.waits);
        let back = std::mem::take(&mut place.back)
            .into_iter()
            .map(|(waits, _)| waits);
        let waiting: Vec<_> = up.chain(back).collect();
        let mut lost = Vec::new();
        for (ask, listener) in place.listeners() {
            if let Listener::Stream { since, .. } = listener {
                since.clear();
                lost.push(ask);
            }
        }
        for ask in lost {
            self.tell(who, Told::Input(Input::Lost { ask }));
        }
        for holder in self.dialled(who) {
            self.tells_line(who, &holder, Hears::Lost);
        }
        for waits in waiting {
            self.answer(who, waits, &Answer::Unreached);
        }
    }

    /// The holders whose letters come to `who` on a connection.
    fn dialled(&mut self, who: W::Who) -> Vec<Holder> {
        let open = self.place(who).open();
        open.map_or_else(Vec::new, |(open, _)| {
            line::lines(open, line::Line::connects)
        })
    }

    /// Tells each source of `who` that waits for the network that it is back.
    fn online(&mut self, who: W::Who) {
        let waits = |_: &(i64, usize), alarm: &mut Alarm<W::Who>| {
            alarm.who == who && matches!(alarm.ring, Ring::Online)
        };
        let waiting: Vec<_> = self.alarms.extract_if(.., waits).collect();
        for (_, Alarm { ask, .. }) in waiting {
            self.tell(who, Told::Holder(OfHolder::Online { ask }));
        }
    }

    /// Makes a new connection for all that comes down to `who`. What was on its way on the old one is lost.
    fn connect(&mut self, who: W::Who) {
        self.place(who).down.clear();
        let asks: Vec<_> = self.place(who).listeners().map(|(ask, _)| ask).collect();
        for ask in asks {
            self.join(who, ask);
        }
        for holder in self.dialled(who) {
            self.dial(who, &holder);
        }
    }

    /// Lets what `ask` listens to at the server come down, from where it was.
    fn join(&mut self, who: W::Who, ask: Handle) {
        let Some(place) = self.places.get_mut(&who) else {
            return;
        };
        let Shown::Open(open) = &mut place.page else {
            return;
        };
        match open.listeners.get_mut(&ask) {
            Some(Listener::Stream { from, since, .. }) => match place.link {
                Link::Joined => {
                    let missed = self.world.missed(who, from, since);
                    place
                        .down
                        .extend(missed.into_iter().map(|frame| Coming::Frame(ask, frame)));
                    self.tell(who, Told::Input(Input::Opened { ask }));
                }
                Link::Cut => self.tell(who, Told::Input(Input::Lost { ask })),
            },
            Some(Listener::Hold { path, last }) => match place.link {
                Link::Joined => {
                    let now = heard(self.world.read(who, path));
                    last.clone_from(&now);
                    place.down.push_back(Coming::Reading(ask, now));
                }
                Link::Cut => {}
            },
            Some(
                Listener::Watch { .. }
                | Listener::Device(_)
                | Listener::Keys(_)
                | Listener::Line(_)
                | Listener::Record { .. }
                | Listener::Undo
                | Listener::Waits(_),
            )
            | None => {}
        }
    }

    fn leave(&mut self, who: W::Who) {
        let place = self.place(who);
        place.page = Shown::Closed;
        place
            .up
            .iter_mut()
            .for_each(|sent| sent.waits = Waits::NOBODY);
        place.back.clear();
        place.down.clear();
        self.alarms.retain(|_, alarm| alarm.who != who);
        self.mail.retain(|(of, _)| *of != who);
    }

    fn start(&mut self, who: W::Who) {
        self.leave(who);
        self.place(who).writes.clear();
        self.opened += 1;
        let held = self.held(who);
        let device = self.device(who).open();
        let flags = self.world.flags(who, &held, self.now, self.opened);
        let place = self.place(who);
        let (page, step) = Page::open(flags, &mut place.log);
        place.page = Shown::Open(Box::new(Open {
            page,
            view: View::Front,
            device,
            held: held.things().to_vec(),
            listeners: BTreeMap::new(),
            lines: BTreeMap::new(),
        }));
        self.perform(who, step);
    }

    /// The page of `who` comes in view or is put away. Each wait begins with the one and is over with the other, as in
    /// `sources.ts`.
    fn turns(&mut self, who: W::Who, view: View) {
        let waits: Vec<_> = match self.place(who).open() {
            Some((open, _)) => match (core::mem::replace(&mut open.view, view), view) {
                (View::Front, View::Hidden) | (View::Hidden, View::Front) => open
                    .listeners
                    .iter()
                    .filter_map(|(ask, listener)| match listener {
                        Listener::Waits(ms) => Some((*ask, *ms)),
                        Listener::Hold { .. }
                        | Listener::Watch { .. }
                        | Listener::Stream { .. }
                        | Listener::Device(_)
                        | Listener::Keys(_)
                        | Listener::Line(_)
                        | Listener::Record { .. }
                        | Listener::Undo => None,
                    })
                    .collect(),
                (View::Front, View::Front) | (View::Hidden, View::Hidden) => return,
            },
            None => return,
        };
        for (ask, ms) in waits {
            match view {
                View::Front => self.waits(who, ask, ms),
                View::Hidden => self.tell(who, Told::Holder(OfHolder::Waited { ask })),
            }
        }
    }

    fn waits(&mut self, who: W::Who, ask: Handle, ms: u32) {
        let ring = Ring::Waited;
        self.alarm(self.now + i64::from(ms), Alarm { who, ask, ring });
    }

    fn alarm(&mut self, at: i64, alarm: Alarm<W::Who>) {
        self.alarms.insert((at, self.set), alarm);
        self.set += 1;
    }

    fn wait(&mut self, until: i64) {
        self.ring(until);
        self.now = until;
    }

    /// Rings each alarm that is due by `until`, at its own time.
    fn ring(&mut self, until: i64) {
        let mut since = 0;
        while let Some(first) = self.alarms.first_entry() {
            let (at, _) = *first.key();
            if at > until {
                return;
            }
            let Alarm { who, ask, ring } = first.remove();
            since = if at > self.now { 0 } else { since + 1 };
            ends(since, "alarms rang");
            self.now = self.now.max(at);
            let done = |body| Told::answered(ask, Answer::Done { body });
            let told = match ring {
                Ring::Once => done(Text::printed(&self.world.clock(who, self.now))),
                Ring::EachFrame => {
                    self.alarm(self.now + FRAME, Alarm { who, ask, ring });
                    done(Text::printed(&()))
                }
                Ring::Online => Told::Holder(OfHolder::Online { ask }),
                Ring::Waited => Told::Holder(OfHolder::Waited { ask }),
                Ring::Record => {
                    self.posts(who, ask);
                    self.read_mail();
                    continue;
                }
            };
            self.tell(who, told);
            self.read_mail();
        }
    }

    /// Changes the listeners and then does the effects, in the order of the browser host (`run.ts`).
    fn perform(&mut self, who: W::Who, Step { listens, effects }: Step<W>) {
        for change in listens {
            match change {
                SubPatch::Start { slot, source } => {
                    self.stop(who, slot);
                    self.listen(who, slot, source);
                }
                SubPatch::Stop { slot } => self.stop(who, slot),
            }
        }
        self.rests(who);
        for effect in effects {
            let line = printed(&effect);
            let line = match self.mean(who, effect) {
                Meant::Asked => Line::Asked { effect: line },
                Meant::Shown => Line::Shown { effect: line },
            };
            self.place(who).log.push(line);
        }
    }

    fn stop(&mut self, who: W::Who, slot: Handle) {
        self.alarms
            .retain(|_, alarm| (alarm.who, alarm.ask) != (who, slot));
        let place = self.place(who);
        place.down.retain(|coming| match coming {
            Coming::Frame(ask, _) | Coming::Reading(ask, _) => *ask != slot,
            Coming::Letter(..) => true,
        });
        let stopped = place
            .open()
            .and_then(|(open, _)| open.listeners.remove(&slot));
        if let Some(Listener::Line(holder)) = stopped {
            self.hushes(who, &holder);
        }
    }

    /// What each listener means. `line.rs` says it for the sources of a page's store.
    fn listen(&mut self, who: W::Who, ask: Handle, source: Source<W>) {
        let sub = match source {
            Listens::Sub(sub) => sub,
            Listens::Store { source, way } => return self.source(who, ask, source, &way),
            Listens::Record { to, words } => {
                self.set += 1;
                let nth = self.set;
                if let Some((open, _)) = self.place(who).open() {
                    open.listeners
                        .insert(ask, Listener::Record { nth, to, words });
                }
                return self.posts(who, ask);
            }
        };
        let listener = match sub {
            Sub::Hold { path } => Listener::Hold {
                last: heard(self.world.read(who, &path)),
                path,
            },
            Sub::Stream { from } => Listener::Stream {
                from,
                last: String::new(),
                since: String::new(),
            },
            Sub::Watch { local } => {
                let last = self.world.local(who, &local, &self.held(who));
                self.tell(who, Told::held(ask, last.clone()));
                Listener::Watch { local, last }
            }
            Sub::Device => match self.place(who).open() {
                Some((
                    Open {
                        device: Sight::Sees(known),
                        ..
                    },
                    _,
                )) => Listener::Device(known.clone()),
                Some(_) | None => return,
            },
            Sub::Keys { keys } => Listener::Keys(keys),
            Sub::At { instant } => {
                let ring = Ring::Once;
                return self.alarm(instant, Alarm { who, ask, ring });
            }
            Sub::Frames => {
                let ring = Ring::EachFrame;
                return self.alarm(self.now + FRAME, Alarm { who, ask, ring });
            }
        };
        if let Some((open, _)) = self.place(who).open() {
            open.listeners.insert(ask, listener);
        }
        self.join(who, ask);
        self.look_at_the_device(self.world.device(who));
    }

    /// What each effect means.
    fn mean(&mut self, who: W::Who, effect: Asked<W>) -> Meant {
        match effect {
            Effect::Get { ask, path } | Effect::Again { ask, path } => {
                self.send(who, Waits::Asks(vec![ask]), Wants::Read(path));
                Meant::Asked
            }
            Effect::Post { ask, path, body } => {
                let post = Request::Post { path, body };
                self.send(who, Waits::Asks(vec![ask]), Wants::Serve(post));
                Meant::Asked
            }
            Effect::Other(own) => {
                let mut asks = Vec::new();
                let _ = own.clone().map(&mut |ask| asks.push(ask));
                self.send(who, Waits::Asks(asks), Wants::Serve(Request::Own(own)));
                Meant::Asked
            }
            Effect::Timer { ask, after } => {
                let ring = Ring::Once;
                self.alarm(self.now + i64::from(after), Alarm { who, ask, ring });
                Meant::Asked
            }
            Effect::Keep { ask, roots } => {
                self.keep(who, roots, Asker::Program(ask));
                Meant::Asked
            }
            Effect::Forget { ask } => {
                let Some((open, _)) = self.place(who).open() else {
                    return Meant::Asked;
                };
                match open.device {
                    Sight::Sees(_) => self.place(who).writes.push_back(Write::Forget { ask }),
                    // Nothing was read, but an earlier page may have left something. A removal needs no room.
                    Sight::Full | Sight::Barred => {
                        self.device(who).remove();
                        self.kept(who, Asker::Program(ask), Keeping::Kept);
                        self.mail.push_back((who, Word::Restart));
                        self.forgotten(self.world.device(who));
                    }
                }
                Meant::Asked
            }
            Effect::Go { href } | Effect::Replace { href } => {
                if href.starts_with('#') {
                    self.tell(who, Told::Input(Input::Moved { hash: href }));
                }
                Meant::Shown
            }
            Effect::Rendered { .. }
            | Effect::Focus { .. }
            | Effect::Scroll { .. }
            | Effect::Copy { .. }
            | Effect::Leave { .. }
            | Effect::Back { .. }
            | Effect::Toast { .. }
            | Effect::Announce { .. }
            | Effect::Mark { .. }
            | Effect::Release => Meant::Shown,
        }
    }

    /// The page of `who` asks its device to keep `roots`. It is told the name of each thing that is the person's.
    fn keep(&mut self, who: W::Who, roots: Vec<Root>, asker: Asker) {
        for root in roots.iter().filter(|root| root.whose == Whose::Person) {
            for thing in std::iter::once(&root.thing).chain(&root.rests) {
                self.tell(who, Told::Wrote(thing.name()));
            }
        }
        let Some((open, _)) = self.place(who).open() else {
            return;
        };
        let why = match open.device {
            Sight::Sees(_) => {
                let write = Write::Keep { roots, asker };
                return self.place(who).writes.push_back(write);
            }
            Sight::Full => Unkept::NoRoom,
            Sight::Barred => Unkept::Barred,
        };
        self.kept(who, asker, Keeping::Unkept(why));
    }

    /// The device of `who` does what their page asked of it. The page may be closed since.
    fn write(&mut self, who: W::Who, write: Write) {
        match write {
            Write::Keep { roots, asker } => {
                let keeping = self.device(who).keep(&roots);
                self.kept(who, asker, keeping);
                self.look_at_the_device(self.world.device(who));
            }
            Write::Replace {
                replaces,
                unsigned,
                opening,
                word,
            } => {
                let keeping = self.device(who).replace(&replaces);
                self.replaced(who, unsigned, opening, word.and(keeping));
                self.look_at_the_device(self.world.device(who));
            }
            Write::Sign {
                unsigned,
                opening,
                word,
            } => self.signs(who, &unsigned, opening, word),
            Write::Forget { ask } => {
                let asker = Asker::Program(ask);
                match self.device(who).keeping {
                    barred @ Keeping::Unkept(Unkept::Barred) => self.kept(who, asker, barred),
                    Keeping::Kept | Keeping::Unkept(Unkept::NoRoom) => {
                        self.device(who).clear();
                        self.kept(who, asker, Keeping::Kept);
                        self.forgotten(self.world.device(who));
                    }
                }
            }
        }
    }

    /// Each page that sees `device` starts again, and what was asked of it before brings nothing.
    fn forgotten(&mut self, device: W::Who) {
        for (&who, place) in &mut self.places {
            if self.world.device(who) != device {
                continue;
            }
            match &place.page {
                Shown::Open(open) => match open.device {
                    Sight::Sees(_) => self.mail.push_back((who, Word::Restart)),
                    // Nothing tells a page that does not see the device.
                    Sight::Full | Sight::Barred => {}
                },
                Shown::Closed => place.writes.clear(),
            }
        }
    }

    fn kept(&mut self, who: W::Who, asker: Asker, keeping: Keeping) {
        match asker {
            Asker::Program(ask) => self.tell(who, Told::Input(Input::Kept { ask, keeping })),
            Asker::Line {
                opening,
                replaces,
                unsigned,
            } => {
                let word = Posted::Done.and(keeping);
                if replaces.is_empty() {
                    self.replaced(who, unsigned, opening, word);
                } else {
                    self.place(who).writes.push_back(Write::Replace {
                        replaces,
                        unsigned,
                        opening,
                        word,
                    });
                }
            }
        }
    }

    /// The device has done with what a letter keeps and replaces, and signs what the letter gave it to sign.
    fn replaced(&mut self, who: W::Who, unsigned: Vec<Unsigned>, opening: usize, word: Posted) {
        if unsigned.is_empty() {
            self.tells_line(who, &Holder::Device, Hears::Posted { opening, word });
        } else {
            self.place(who).writes.push_back(Write::Sign {
                unsigned,
                opening,
                word,
            });
        }
    }

    /// The device of `who` signs `unsigned`, whether or not it had room for them. The page hears the signatures before it
    /// hears what became of the letter.
    fn signs(&mut self, who: W::Who, unsigned: &[Unsigned], opening: usize, word: Posted) {
        let things = unsigned.iter().map(|one| self.world.signs(who, one));
        let things = things.collect();
        self.tells_line(who, &Holder::Device, Hears::Signed { things });
        self.tells_line(who, &Holder::Device, Hears::Posted { opening, word });
    }

    fn send(&mut self, who: W::Who, waits: Waits, asked: Wants<W>) {
        let place = self.place(who);
        match place.link {
            Link::Joined => place.up.push_back(Sent {
                waits,
                wants: asked,
            }),
            Link::Cut => self.answer(who, waits, &Answer::Unreached),
        }
    }

    /// Tells the pages of `device` what came and went on it.
    fn look_at_the_device(&mut self, device: W::Who) {
        let Some(store) = self.devices.get(&device) else {
            return;
        };
        for (&who, place) in &mut self.places {
            if self.world.device(who) != device {
                continue;
            }
            for (ask, listener) in place.listeners() {
                match listener {
                    Listener::Device(known) => {
                        if let Some(changes) = store.since(known) {
                            *known = store.known();
                            self.mail.push_back((who, Word::Told(changes.told(ask))));
                        }
                    }
                    Listener::Watch { local, last } => {
                        let now = self.world.local(who, local, &store.held());
                        if *last != now {
                            *last = now.clone();
                            self.mail.push_back((who, Word::Told(Told::held(ask, now))));
                        }
                    }
                    Listener::Hold { .. }
                    | Listener::Stream { .. }
                    | Listener::Keys(_)
                    | Listener::Line(_)
                    | Listener::Record { .. }
                    | Listener::Undo
                    | Listener::Waits(_) => {}
                }
            }
            let line = place.open().and_then(|(open, _)| match open.device {
                Sight::Sees(_) => open.lines.get_mut(&Holder::Device),
                // Such a page hears nothing of what other tabs keep.
                Sight::Full | Sight::Barred => None,
            });
            if let Some(known) = line.and_then(line::Line::device)
                && let Some(changes) = store.since(known)
            {
                *known = store.known();
                let hears = changes.heard().into_iter();
                self.mail
                    .extend(hears.map(|hears| (who, Word::Line(Holder::Device, hears))));
            }
        }
    }
}

/// What the interpreter did with an effect.
enum Meant {
    /// An answer may come of it.
    Asked,
    /// It changed only what the person sees or hears.
    Shown,
}
