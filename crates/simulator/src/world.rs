use std::collections::BTreeSet;

use prosopon::{Asks, Device, Effect, Given, Never, Sub, Thing, Unsigned};
use serde::Serialize;
use viewtree::asks::Handle;
use viewtree::host::Hosted;
use viewtree::live::Source;
use viewtree::{Answer, Program};

use crate::moves::{Deed, Move};
use crate::page::printed;

/// What a program asks for, as an [`Effect`]. A program that asks for nothing asks for nothing of an effect.
pub trait Asking {
    type Body: Clone + Serialize;
    type Own: Clone + Serialize + Asks<Handle, ()>;

    fn effect(self) -> Effect<Handle, Self::Body, Self::Own>;
}

impl<B: Clone + Serialize, X: Clone + Serialize + Asks<Handle, ()>> Asking
    for Effect<Handle, B, X>
{
    type Body = B;
    type Own = X;

    fn effect(self) -> Self {
        self
    }
}

impl Asking for Never {
    type Body = Never;
    type Own = Never;

    fn effect(self) -> Effect<Handle, Never, Never> {
        match self {}
    }
}

/// One source of a program, in the words of the interpreter.
pub enum Listens<Local, Key, From, Way> {
    Sub(Sub<Local, Key, From>),
    /// A source of the page's store. `way` is what the program says beside it of how its letters travel.
    Store {
        source: Source<Vec<Given>>,
        way: Way,
    },
    /// What the page says to a server of record, as `sources.store` carries it: a letter with these words is posted to
    /// `to`, and posted again a while after each answer.
    Record {
        to: From,
        words: String,
    },
}

/// What a program listens to. A program whose sources are a sum gives each of them its meaning here.
pub trait Listening {
    type Local: Clone;
    type Key: Clone + Ord + Serialize;
    /// The address of a stream, or of a mailbox.
    type From: Clone + PartialEq;
    /// What the program says of how the letters of its store travel, beside each source of it.
    type Way;

    fn source(self) -> Listens<Self::Local, Self::Key, Self::From, Self::Way>;
}

impl<L: Clone, K: Clone + Ord + Serialize, F: Clone + PartialEq> Listening for Sub<L, K, F> {
    type Local = L;
    type Key = K;
    type From = F;
    type Way = Never;

    fn source(self) -> Listens<L, K, F, Never> {
        Listens::Sub(self)
    }
}

impl Listening for Source<Vec<Given>> {
    type Local = Never;
    type Key = Never;
    /// A path.
    type From = String;
    type Way = ();

    fn source(self) -> Listens<Never, Never, String, ()> {
        Listens::Store {
            source: self,
            way: (),
        }
    }
}

impl Listening for Never {
    type Local = Never;
    type Key = Never;
    type From = Never;
    type Way = Never;

    fn source(self) -> Listens<Never, Never, Never, Never> {
        match self {}
    }
}

/// A program a system can run: one that speaks the language of `prosopon`.
pub trait Page: Hosted<Told: Asking> {}

impl<P: Hosted<Told: Asking>> Page for P {}

type Told<W> = <<W as World>::Page as Hosted>::Told;
type Heard<W> = <W as World>::Hears;
pub(crate) type Body<W> = <Told<W> as Asking>::Body;
pub(crate) type Own<W> = <Told<W> as Asking>::Own;
pub(crate) type Local<W> = <Heard<W> as Listening>::Local;
pub(crate) type Key<W> = <Heard<W> as Listening>::Key;
pub(crate) type From<W> = <Heard<W> as Listening>::From;
pub(crate) type Way<W> = <Heard<W> as Listening>::Way;
/// What the program of `W` knows.
pub type Model<W> = <<W as World>::Page as Program>::Model;

/// A move of the system of `W`.
pub type MoveOf<W> = Move<<W as World>::Who, <W as World>::Act, <W as World>::Event>;

/// What a request that may change the server carries.
#[derive(Debug, Clone, PartialEq)]
pub enum Request<Body, Own, To = Never> {
    /// One request of a letter to another holder of the page's store.
    Letter {
        to: To,
        words: String,
    },
    Post {
        path: String,
        body: Body,
    },
    /// An effect of the application's own.
    Own(Own),
}

/// The mailboxes between a page and another holder of its store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mail<From> {
    /// Where the page's letters go.
    pub to: From,
    /// Where the holder's letters come from.
    pub from: From,
    /// The id of the last frame that the page read before it was opened; empty when it read none. The carrier in the
    /// browser goes on from the last frame it handed over, also on a stream that is made anew. One that forgets it is told
    /// less than [`World::missed`] gives here.
    pub after: String,
}

/// What a frame of a mailbox brings.
#[derive(Debug, Clone)]
pub struct Brought {
    pub things: Vec<Thing>,
    /// What the host tells the page as its [`Input::Context`](prosopon::Input::Context) after the things.
    pub context: Option<serde_json::Value>,
}

/// One frame of a stream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    /// The name the stream goes on from after a lost connection; empty when its server gives none.
    pub id: String,
    pub words: String,
}

/// A frame for whoever `to` is, if their page listens to `from`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pushed<Who, From> {
    pub to: Who,
    pub from: From,
    pub frame: Frame,
}

/// What comes of a request: its answer, and the frames the server pushes because of it.
#[derive(Debug, Clone)]
pub struct Served<Who, From> {
    pub answer: Answer,
    pub pushed: Vec<Pushed<Who, From>>,
}

/// A server that has no such path.
fn unknown() -> Answer {
    Answer::Refused {
        status: 404,
        words: "Not found".to_owned(),
    }
}

/// The state of an application's server, and what its people are. An application gives one, for all its tests. A test
/// calls the real handler where the server is Rust.
pub trait World: Clone {
    type Page: Page;
    /// What the page listens to: its own `Sub`, or a type that holds it if the test cannot give that one
    /// [`Listening`].
    type Hears: Listening + core::convert::From<<Self::Page as Program>::Sub>;
    /// Who can sit at a page. Two tabs of one person are two of these on one [`World::device`].
    type Who: Copy + Ord + core::fmt::Debug;
    /// What a person can do.
    type Act: Clone + core::fmt::Debug;
    /// What happens at the server by itself, as a job that ends or a person who changes something there. It is
    /// [`Never`] for a server that only answers.
    type Event: Clone + core::fmt::Debug;

    /// What the clock of the device of `who` reads at `now`, both in epoch ms.
    fn clock(&self, who: Self::Who, now: i64) -> i64 {
        let _ = who;
        now
    }

    /// The flags the page is opened with, as JSON. `held` is what the device holds, and `now` the time in epoch ms.
    /// This is the `nth` page that the schedule opens: a page that draws a name at each load takes it from this number.
    fn flags(&self, who: Self::Who, held: &Device, now: i64, nth: usize) -> String;

    /// What `act` is to the program, one after the other.
    fn acts(
        &self,
        who: Self::Who,
        act: &Self::Act,
    ) -> Vec<Deed<<Self::Page as Program>::Msg, Key<Self>>>;

    /// Whose device `who` uses. Pages of one device hold the same things.
    fn device(&self, who: Self::Who) -> Self::Who {
        who
    }

    /// The server's answer to a GET. It cannot change the server, so a held path is read whenever the server changed.
    fn read(&self, who: Self::Who, path: &str) -> Answer {
        let _ = (who, path);
        unknown()
    }

    /// The server's answer to any other request, which is asked of it at `now`.
    fn serve(
        &mut self,
        who: Self::Who,
        now: i64,
        request: Request<Body<Self>, Own<Self>, From<Self>>,
    ) -> Served<Self::Who, From<Self>> {
        let _ = (who, now, request);
        Served {
            answer: unknown(),
            pushed: Vec::new(),
        }
    }

    /// The frames the server pushes because `event` happened at `now`. A held path is read again by itself.
    fn happens(&mut self, now: i64, event: Self::Event) -> Vec<Pushed<Self::Who, From<Self>>>;

    /// The frames the server sends to a stream that opens, which last heard the id `after`.
    fn missed(&self, who: Self::Who, from: &From<Self>, after: &str) -> Vec<Frame> {
        let _ = (who, from, after);
        Vec::new()
    }

    /// Where the letters between `who` and the other holder of this name travel, for a page that says `way` of them.
    /// It is asked at the first letter to that holder, and holds until the page closes.
    fn mail(&self, who: Self::Who, holder: &str, way: &Way<Self>) -> Mail<From<Self>>;

    /// A letter as the bodies of its requests. Each arrives or is lost by itself, and the letter is done when all are.
    fn letters(&self, letter: &[Thing]) -> Vec<String> {
        vec![printed(&letter)]
    }

    /// What `unsigned` is once the device of `who` has signed it with its key.
    ///
    /// # Panics
    /// The page asks for a signature, and the world gives its devices no key.
    fn signs(&self, who: Self::Who, unsigned: &Unsigned) -> Thing {
        panic!(
            "the device of {who:?} has no key to sign {} with",
            unsigned.says
        )
    }

    /// What `frame` brings to `who` from the mailbox of the holder of this name.
    ///
    /// # Panics
    /// The frame is not what [`World::letters`] prints when it is not given.
    fn brings(&self, who: Self::Who, holder: &str, frame: &Frame) -> Brought {
        let _ = (who, holder);
        let things = prodrome_json::from_str(&frame.words)
            .unwrap_or_else(|refused| panic!("{refused}, in {}", frame.words));
        Brought {
            things,
            context: None,
        }
    }

    /// What the page reads of its own device for `local`.
    fn local(&self, who: Self::Who, local: &Local<Self>, held: &Device) -> Answer {
        let _ = (who, local, held);
        unknown()
    }
}

/// What the laws of convergence and of keeping need: a place knows a set of facts, and reads what they mean.
pub trait Reads: World {
    /// Something that is true from when it happened on.
    type Fact: Ord + Clone + core::fmt::Debug;
    /// What the person reads on the page.
    type Reading: PartialEq + core::fmt::Debug;

    fn facts(&self, model: &Model<Self>) -> BTreeSet<Self::Fact>;

    fn reads(&self, model: &Model<Self>) -> Self::Reading;

    /// What a page of `who` reads that has `facts`, and that sees these things on its device. It is written
    /// from the facts alone and not with the program's own functions, or the law compares the program with itself.
    fn meaning(
        &self,
        who: Self::Who,
        facts: &BTreeSet<Self::Fact>,
        things: &[Thing],
    ) -> Self::Reading;
}
