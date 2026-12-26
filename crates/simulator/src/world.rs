use std::collections::BTreeSet;

use prosopon::{Asks, Device, Effect, Never, Sub, Thing};
use serde::Serialize;
use viewtree::asks::Handle;
use viewtree::host::Hosted;
use viewtree::{Answer, Program};

use crate::moves::{Deed, Move};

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

/// What a program listens to, as a [`Sub`]. A program that listens to nothing listens to nothing of a sub.
pub trait Listening {
    type Local: Clone;
    type Key: Clone + Ord + Serialize;
    type From: Clone + PartialEq;

    fn source(self) -> Sub<Self::Local, Self::Key, Self::From>;
}

impl<L: Clone, K: Clone + Ord + Serialize, W: Clone + PartialEq> Listening for Sub<L, K, W> {
    type Local = L;
    type Key = K;
    type From = W;

    fn source(self) -> Self {
        self
    }
}

impl Listening for Never {
    type Local = Never;
    type Key = Never;
    type From = Never;

    fn source(self) -> Sub<Never, Never, Never> {
        match self {}
    }
}

/// A program a system can run: one that speaks the language of `prosopon`.
pub trait Page: Hosted<Told: Asking, Sub: Listening> {}

impl<P: Hosted<Told: Asking, Sub: Listening>> Page for P {}

type Told<W> = <<W as World>::Page as Hosted>::Told;
type Heard<W> = <<W as World>::Page as Program>::Sub;
pub(crate) type Body<W> = <Told<W> as Asking>::Body;
pub(crate) type Own<W> = <Told<W> as Asking>::Own;
pub(crate) type Local<W> = <Heard<W> as Listening>::Local;
pub(crate) type Key<W> = <Heard<W> as Listening>::Key;
pub(crate) type From<W> = <Heard<W> as Listening>::From;
/// What the program of `W` knows.
pub type Model<W> = <<W as World>::Page as Program>::Model;

/// A move of the system of `W`.
pub type MoveOf<W> = Move<<W as World>::Who, <W as World>::Act, <W as World>::Event>;

/// What a request that may change the server carries.
#[derive(Debug, Clone, PartialEq)]
pub enum Request<Body, Own> {
    Post {
        path: String,
        body: Body,
    },
    /// An effect of the application's own.
    Own(Own),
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
    /// Who can sit at a page. Two tabs of one person are two of these on one [`World::device`].
    type Who: Copy + Ord + core::fmt::Debug;
    /// What a person can do.
    type Act: Clone + core::fmt::Debug;
    /// What happens at the server by itself, as a job that ends or a person who changes something there. It is
    /// [`Never`] for a server that only answers.
    type Event: Clone + core::fmt::Debug;

    /// The flags the page is opened with, as JSON. `held` is what the device holds, and `now` the time in epoch ms.
    fn flags(&self, who: Self::Who, held: &Device, now: i64) -> String;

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
        request: Request<Body<Self>, Own<Self>>,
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
