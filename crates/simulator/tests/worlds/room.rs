//! A room in which Ada and Bo sit down and write to each other. A page is at the door until its person sits down. Two
//! facts are its own: how its person sits, and how far it has read the letters that the server keeps for that person. It
//! keeps them beside the talk, so a page that opens again is in the room, and is sent only the letters after those it read.

use std::collections::{BTreeMap, BTreeSet};

use prodrome_json::FromJson;
use prosopon::{Device, Facts, Given, Line, Never, Root, Thing, Unsigned};
use prosopon_store::Alongside;
use prosopon_store::people::People;
use prosopon_store::proof::Signed;
use prosopon_store::run::Run;
use prosopon_store::shelf::Shelf;
use prosopon_talk::letters::whose;
use prosopon_talk::pair::{Message, Pair, Place, Said, Side};
use serde::Serialize;
use serde_json::json;
use simulator::{
    Brought, Deed, Frame, Listening, Listens, Mail, Model, Pushed, Reads, Request, Served, World,
};
use viewtree::host::Hosted;
use viewtree::live::{self, Live, Spoken};
use viewtree::replica::Computes;
use viewtree::state::Holder;
use viewtree::{Answer, Beside, Handle, Node, Parts, Program, Subs, Text, Whose, page};

use super::keys::{keys, signed};

/// How a person sits. A later state says more than an earlier one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, FromJson)]
pub enum Seat {
    Alone,
    /// The other has written.
    Met,
}

/// A fact of the page's own, as the device has it.
#[derive(Serialize, FromJson)]
enum Fact {
    Sits(Seat),
    Read(usize),
}

/// What the page knows by itself. By default nobody has sat down, and no letter was read.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Own {
    pub seat: Option<Seat>,
    /// How many of the letters for this person were read.
    pub read: usize,
}

impl Own {
    const fn sits(seat: Seat) -> Self {
        Self {
            seat: Some(seat),
            read: 0,
        }
    }
}

impl Facts for Own {
    fn read(thing: &Thing) -> Option<Self> {
        Some(match prodrome_json::from_slice(thing.bytes()).ok()? {
            Fact::Sits(seat) => Self::sits(seat),
            Fact::Read(read) => Self { seat: None, read },
        })
    }

    fn join(self, other: Self) -> Self {
        Self {
            seat: self.seat.max(other.seat),
            read: self.read.max(other.read),
        }
    }

    fn roots(&self) -> Vec<Root> {
        let root = |whose, fact: Fact| Root::of(whose, Thing::from(json!(fact).to_string()));
        let seat = self.seat.map(|seat| root(Whose::Person, Fact::Sits(seat)));
        let read = (self.read > 0).then(|| root(Whose::Outside, Fact::Read(self.read)));
        seat.into_iter().chain(read).collect()
    }
}

#[derive(Parts)]
#[store(Alongside<Shelf<Said, Signed, People>, Own>)]
#[expect(dead_code, reason = "a struct of parts is never a value")]
pub struct State {
    #[place(shared = "talk")]
    said: Said,
}

#[derive(Clone)]
pub enum Stage {
    Door,
    Room(Box<Live<State>>),
}

#[derive(Clone)]
pub struct Page {
    who: Side,
    run: Run,
    pub stage: Stage,
    /// What it showed when it opened, and after each update since then.
    pub was: Vec<Option<Shown>>,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Sit,
    Write(&'static str, u64),
    Heard(Spoken<Line>),
    /// The letters that came before were all up to this one.
    Read(usize),
}

/// What to say to a holder of the talk, and after which letter the server is to begin.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Sub {
    read: usize,
    #[serde(flatten)]
    source: live::Source<Vec<Given>>,
}

#[derive(FromJson)]
pub struct Opening {
    who: Side,
    run: Run,
    device: Device,
}

/// Which letters a delivery ends with: all up to this one.
#[derive(FromJson)]
pub struct Upto {
    read: usize,
}

/// The room, for one who sits. The device has `things`.
fn enter(who: Side, run: Run, own: Own, things: &[Thing]) -> Stage {
    let shelf = || {
        let pair = Pair::new(keys())?;
        pair.shelf(who, run, pair.first()?)
    };
    let mut talk = Live::start(StateReplica {
        store: Alongside::new(shelf().expect("the talk begins"), own),
        said: Computes::tab(),
    });
    let things = things.to_vec();
    let opened = live::Heard::Took(Line::Opened { things });
    talk.step(live::Msg::Heard(Spoken::Device(opened)));
    Stage::Room(Box::new(talk))
}

fn own(talk: &Live<State>) -> &Own {
    talk.facts().expect("the talk began")
}

fn said(talk: &Live<State>) -> &BTreeMap<Place, Message> {
    &talk.known().expect("the talk began").said.value
}

pub struct Room;

impl Program for Room {
    type Model = Page;
    type Msg = Msg;
    type Effect = Never;
    type Flags = Opening;
    type Slot = live::Slot;
    type Sub = Sub;

    fn init(Opening { who, run, device }: Opening) -> (Page, Vec<Never>) {
        let own = Own::of(device.things());
        let stage = match own.seat {
            Some(_) => enter(who, run, own, device.things()),
            None => Stage::Door,
        };
        let was = vec![shown(&stage)];
        (
            Page {
                who,
                run,
                stage,
                was,
            },
            Vec::new(),
        )
    }

    fn update(page: &mut Page, msg: Msg) -> Vec<Never> {
        match (&mut page.stage, msg) {
            (Stage::Door, Msg::Sit) => {
                page.stage = enter(page.who, page.run, Own::sits(Seat::Alone), &[]);
            }
            (Stage::Room(talk), Msg::Write(words, at)) => {
                let id = format!("{at} {} by {}", said(talk).len(), page.who.name());
                talk.step(live::Msg::Write(State::said((id, words.to_owned())), at));
            }
            (Stage::Room(talk), Msg::Heard(spoken)) => {
                talk.step(live::Msg::Heard(spoken));
                if said(talk).values().any(|said| said.by != page.who) {
                    talk.learn(Own::sits(Seat::Met));
                }
            }
            (Stage::Room(talk), Msg::Read(read)) => talk.learn(Own { seat: None, read }),
            // Nothing is said and nothing comes at the door, and who sits stays.
            (Stage::Door, Msg::Write(..) | Msg::Heard(_) | Msg::Read(_))
            | (Stage::Room(_), Msg::Sit) => {}
        }
        page.was.push(shown(&page.stage));
        Vec::new()
    }

    fn view(page: &Page) -> Node<Msg> {
        components::label(format!("{:?}", shown(&page.stage)))
    }

    fn subscriptions(page: &Page) -> Subs<live::Slot, Sub> {
        match &page.stage {
            Stage::Door => Subs::new(),
            Stage::Room(talk) => {
                let read = own(talk).read;
                let sub = |source| Sub { read, source };
                talk.sources().map(|slot| slot, sub)
            }
        }
    }
}

impl Hosted for Room {
    type Told = Never;
    fn told(effect: Never, _: impl FnMut(live::Slot) -> Handle) -> Never {
        effect
    }

    type Input = page::Input<prosopon::Input<Upto, Handle, Handle, Handle, Beside>>;
    fn input(input: Self::Input, ask: impl FnOnce(Handle) -> Option<live::Slot>) -> Option<Msg> {
        match input.heard() {
            Ok((handle, heard)) => ask(handle)?.hears(heard).map(Msg::Heard),
            Err(prosopon::Input::Context(Upto { read })) => Some(Msg::Read(read)),
            Err(_) => None,
        }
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
    type From = Side;
    type Way = usize;

    fn source(self) -> Listens<Never, Never, Side, usize> {
        Listens::Store {
            source: self.source,
            way: self.read,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Do {
    Sits,
    /// These words, at this instant.
    Writes(&'static str, u64),
}

/// The server: the letters for Ada and those for Bo, each in the order in which they came.
#[derive(Debug, Clone, Default)]
pub struct Post(BTreeMap<Side, Vec<String>>);

fn sent(number: usize, words: &str) -> Frame {
    Frame {
        id: number.to_string(),
        words: words.to_owned(),
    }
}

fn number(id: &str) -> usize {
    id.parse().expect("the server numbers its letters")
}

impl World for Post {
    type Page = Room;
    type Hears = Sub;
    type Who = Side;
    type Act = Do;
    type Event = Never;

    fn flags(&self, who: Side, held: &Device, _: i64, nth: usize) -> String {
        json!({ "who": who, "run": format!("{nth:064x}"), "device": held }).to_string()
    }

    fn acts(&self, _: Side, act: &Do) -> Vec<Deed<Msg, Never>> {
        vec![Deed::Tells(match *act {
            Do::Sits => Msg::Sit,
            Do::Writes(words, at) => Msg::Write(words, at),
        })]
    }

    fn signs(&self, who: Side, unsigned: &Unsigned) -> Thing {
        signed(who, unsigned)
    }

    fn mail(&self, who: Side, holder: &str, read: &usize) -> Mail<Side> {
        let to = whose(&Holder::Other(holder.to_owned()), &keys())
            .expect("the holder is one of the two");
        Mail {
            to,
            from: who,
            after: read.to_string(),
        }
    }

    fn serve(
        &mut self,
        _: Side,
        _: i64,
        request: Request<Never, Never, Side>,
    ) -> Served<Side, Side> {
        match request {
            Request::Letter { to, words } => {
                let letters = self.0.entry(to).or_default();
                letters.push(words);
                Served {
                    answer: Answer::Done {
                        body: Text::printed(&()),
                    },
                    pushed: vec![Pushed {
                        to,
                        from: to,
                        frame: sent(letters.len(), &letters[letters.len() - 1]),
                    }],
                }
            }
            Request::Post { body: never, .. } | Request::Own(never) => match never {},
        }
    }

    fn happens(&mut self, _: i64, event: Never) -> Vec<Pushed<Side, Side>> {
        match event {}
    }

    fn missed(&self, _: Side, from: &Side, after: &str) -> Vec<Frame> {
        let letters = (1..).zip(self.0.get(from).into_iter().flatten());
        letters
            .skip(number(after))
            .map(|(number, words)| sent(number, words))
            .collect()
    }

    fn brings(&self, _: Side, _: &str, frame: &Frame) -> Brought {
        Brought {
            things: prodrome_json::from_str(&frame.words).expect("a letter is things"),
            context: Some(json!({ "read": number(&frame.id) })),
        }
    }
}

/// What a page in the room shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    pub own: Own,
    pub said: Vec<String>,
}

/// None at the door.
fn shown(stage: &Stage) -> Option<Shown> {
    match stage {
        Stage::Door => None,
        Stage::Room(talk) => Some(Shown {
            own: *own(talk),
            said: said(talk).values().map(|said| said.words.clone()).collect(),
        }),
    }
}

impl Reads for Post {
    type Fact = (i64, String, Side, String);
    type Reading = Vec<String>;

    fn facts(&self, page: &Model<Self>) -> BTreeSet<Self::Fact> {
        match &page.stage {
            Stage::Door => BTreeSet::new(),
            Stage::Room(talk) => {
                let said = said(talk).iter();
                said.map(|((at, name), said)| (*at, name.to_hex(), said.by, said.words.clone()))
                    .collect()
            }
        }
    }

    fn reads(&self, page: &Model<Self>) -> Self::Reading {
        shown(&page.stage).map_or_else(Vec::new, |shown| shown.said)
    }

    fn meaning(&self, _: Side, facts: &BTreeSet<Self::Fact>, _: &[Thing]) -> Self::Reading {
        facts.iter().map(|(.., words)| words.clone()).collect()
    }
}
