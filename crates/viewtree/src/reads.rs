//! Pages that only read: a page of what the server answers, with no write and so no store, replica or clock.
//!
//! A [`Read<T>`] is a question, or two joined, and how to stand its answers as a `T`. It is the
//! [`Reading`] of `kit` made from the newest answer to each question, so it adds no second reading type: `map`
//! is [`Reading::map`] and `zip` is [`Reading::both`], where an error beats loading and the first error wins.
//! The questions a read asks are a set of paths: [`Read::questions`] of `read(q)` is `{path of q}`, of `map` the
//! same set, and of `zip` the union. A question carries its place, so the host serves each one as a GET of its path.
//!
//! [`page`] pairs a read with a view of the answer, `fn(&T) -> Node`. The view is given the answer and never a
//! standing, so a page cannot forget the loading or the refused case: the library draws "Loading…" until every
//! answer has come and, when the server was not reached and an answer is still missing, the words and a "Try again"
//! press. An answer already held stays shown through a lost connection.
//!
//! The runtime holds the body of the newest answer to each path, as `Computes::Server { newest }` does for a page
//! that writes, and listens to each path as a [`Fetching::Get`]. Offline, it waits for the network; "Try again", and
//! the network's return, ask again. [`Reads`] is that runtime, a [`Program`] and a [`Hosted`] one, for an app to
//! export.

use std::collections::{BTreeMap, BTreeSet};
use std::marker::PhantomData;
use std::rc::Rc;

use serde::de::DeserializeOwned;

use crate::gap::TRY_AGAIN;
use crate::host::Hosted;
use crate::kinded;
use crate::kit::{Reading, button, para};
use crate::node::{Never, Node, Tag, el};
use crate::page::{Heard, Input, Reply};
use crate::program::Program;
use crate::replica::Reach;
use crate::subs::Subs;

/// A question the server answers: the path the host fetches, and the type of the answer.
pub trait Question {
    type Answer: DeserializeOwned + Clone + 'static;
    /// The path the host fetches for the answer.
    fn path(&self) -> String;
}

/// A question as a type: `question!(Added, "/added", u64)`.
#[macro_export]
macro_rules! question {
    ($name:ident, $path:expr, $answer:ty) => {
        struct $name;
        impl $crate::reads::Question for $name {
            type Answer = $answer;
            fn path(&self) -> String {
                $path.to_owned()
            }
        }
    };
}

/// What a person sees while an answer is missing and the server was not reached.
pub const NO_ANSWER: &str = "The answer did not come. Check the connection and try again.";

/// The body of the newest answer to each path, as the server last said it, and whether it was reached.
#[derive(Debug, Clone, PartialEq)]
pub struct Newest {
    bodies: BTreeMap<String, Vec<u8>>,
    reach: Reach,
}

impl Default for Newest {
    fn default() -> Self {
        Self {
            bodies: BTreeMap::new(),
            reach: Reach::Online,
        }
    }
}

impl Newest {
    /// The server answered `path`: the body replaces the one before it, and the server is reached.
    pub fn hear(&mut self, path: String, body: Vec<u8>) {
        self.bodies.insert(path, body);
        self.reach = Reach::Online;
    }

    /// The server was not reached. The answers held are kept.
    pub fn lose(&mut self) {
        self.reach = Reach::Offline;
    }

    /// The network is back, or the person asked again.
    pub fn retry(&mut self) {
        self.reach = Reach::Online;
    }

    fn standing<A: DeserializeOwned>(&self, path: &str) -> Reading<A> {
        match (self.bodies.get(path), self.reach) {
            (Some(body), _) => serde_json::from_slice(body).map_or_else(
                |_| Reading::Error {
                    e: NO_ANSWER.to_owned(),
                },
                |v| Reading::Val { v },
            ),
            (None, Reach::Online) => Reading::Loading,
            (None, Reach::Offline) => Reading::Error {
                e: NO_ANSWER.to_owned(),
            },
        }
    }
}

/// How the newest answers stand as a `T`.
type Stand<T> = Rc<dyn Fn(&Newest) -> Reading<T>>;

/// What to ask and how to stand its answers as a `T`.
pub struct Read<T> {
    asks: BTreeSet<String>,
    stand: Stand<T>,
}

// By hand: a derive would ask `T` to be `Clone`.
impl<T> Clone for Read<T> {
    fn clone(&self) -> Self {
        Self {
            asks: self.asks.clone(),
            stand: Rc::clone(&self.stand),
        }
    }
}

/// The read of one question.
#[must_use]
pub fn read<Q: Question>(question: &Q) -> Read<Q::Answer> {
    let path = question.path();
    Read {
        asks: BTreeSet::from([path.clone()]),
        stand: Rc::new(move |newest| newest.standing(&path)),
    }
}

impl<T: 'static> Read<T> {
    /// The questions the read asks.
    #[must_use]
    pub const fn questions(&self) -> &BTreeSet<String> {
        &self.asks
    }

    /// How the newest answers stand as a `T`.
    #[must_use]
    pub fn stand(&self, newest: &Newest) -> Reading<T> {
        (self.stand)(newest)
    }

    /// The same questions, the answer changed.
    #[must_use]
    pub fn map<U: 'static>(self, f: fn(T) -> U) -> Read<U> {
        let stand = self.stand;
        Read {
            asks: self.asks,
            stand: Rc::new(move |newest| stand(newest).map(f)),
        }
    }

    /// Both reads' questions; the answer is both answers once both have come.
    #[must_use]
    pub fn zip<U: Clone + 'static>(self, other: Read<U>) -> Read<(T, U)>
    where
        T: Clone,
    {
        let (a, b) = (self.stand, other.stand);
        Read {
            asks: self.asks.union(&other.asks).cloned().collect(),
            stand: Rc::new(move |newest| {
                a(newest)
                    .both(&b(newest))
                    .map(|(a, b)| (a.clone(), b.clone()))
            }),
        }
    }
}

/// A page that reads: the answer, and how it is drawn.
pub struct Page<T> {
    pub reads: Read<T>,
    pub view: fn(&T) -> Node<Never>,
}

/// A page of what the server answers.
#[must_use]
pub const fn page<T>(reads: Read<T>, view: fn(&T) -> Node<Never>) -> Page<T> {
    Page { reads, view }
}

/// An app's page of reads, as a type the runtime can name.
pub trait Defines: 'static {
    type T: Clone + 'static;
    fn page() -> Page<Self::T>;
}

/// The runtime of a page of reads.
pub struct Reads<D>(PhantomData<D>);

/// The source of a page of reads: a GET of one path, or a wait for the network.
#[derive(Debug, Clone, PartialEq, serde::Serialize, ts_rs::TS)]
#[serde(tag = "type")]
pub enum Fetching {
    Get { path: String },
    Wait,
}

/// The name of a source: one for each path asked, and one for the wait while the server is out of reach.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Slot {
    Path(String),
    Network,
}

kinded!(Slot: Path, Network);

#[derive(Clone)]
pub enum Msg {
    /// A path was answered with a body, or the server was not reached, or the network is back.
    Heard(Heard<(String, Vec<u8>)>),
    Again,
}

impl<D: Defines> Program for Reads<D> {
    type Model = Newest;
    type Msg = Msg;
    type Effect = Never;
    type Flags = ();
    type Slot = Slot;
    type Sub = Fetching;

    fn init((): ()) -> (Newest, Vec<Never>) {
        (Newest::default(), Vec::new())
    }

    fn update(newest: &mut Newest, msg: Msg) -> Vec<Never> {
        match msg {
            Msg::Heard(Heard::Took((path, body))) => newest.hear(path, body),
            Msg::Heard(Heard::Unreached) => newest.lose(),
            Msg::Heard(Heard::Online) | Msg::Again => newest.retry(),
        }
        Vec::new()
    }

    fn view(newest: &Newest) -> Node<Msg> {
        let Page { reads, view } = D::page();
        match reads.stand(newest) {
            Reading::Loading => para("loading", "Loading…"),
            Reading::Error { e } => el(Tag::Div)
                .child(para("refused", e))
                .child(button("again", TRY_AGAIN, Msg::Again))
                .node(),
            Reading::Val { v } => view(&v).map(|never| match never {}),
        }
    }

    fn subscriptions(newest: &Newest) -> Subs<Slot, Fetching> {
        match newest.reach {
            Reach::Online => D::page()
                .reads
                .questions()
                .iter()
                .map(|path| {
                    (
                        Slot::Path(path.clone()),
                        Fetching::Get { path: path.clone() },
                    )
                })
                .collect(),
            Reach::Offline => Subs::new().with(Slot::Network, Fetching::Wait),
        }
    }
}

impl<D: Defines> Hosted for Reads<D> {
    type Told = Never;
    fn told(effect: Never, _: impl FnMut(Slot) -> crate::Handle) -> Never {
        effect
    }

    type Input = Input<Never>;
    fn input(input: Input<Never>, ask: impl FnOnce(crate::Handle) -> Option<Slot>) -> Option<Msg> {
        match input.heard() {
            Ok((handle, heard)) => ask(handle).map(|_| Msg::Heard(heard)),
            Err(never) => match never {},
        }
    }

    type Reply = Reply<Never>;
    fn reply(
        reply: Reply<Never>,
        text: Vec<u8>,
        ask: impl FnOnce(crate::Handle) -> Option<Slot>,
    ) -> Option<Msg> {
        match reply.stored() {
            Ok(handle) => ask(handle).and_then(|slot| match slot {
                Slot::Path(path) => Some(Msg::Heard(Heard::Took((path, text)))),
                Slot::Network => None,
            }),
            Err(never) => match never {},
        }
    }
}
