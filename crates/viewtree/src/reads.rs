//! Pages that only read: a page of what the server answers, with no write and so no store, replica or clock.
//!
//! A [`Read<T>`] is a question, or two joined, and how to stand its answers as a `T`. It is the
//! [`Reading`] of `kit` made from the newest answer to each question, so it adds no second reading type: `map`
//! is [`Reading::map`] and `zip` is [`Reading::both`], where an error beats loading and the first error wins.
//! The questions a read asks are a set: [`Read::questions`] of `read(q)` is `{q}`, of `map` the same set, and of
//! `zip` the union.
//!
//! [`page`] pairs a read with a view of the answer, `fn(&T) -> Node`. The view is given the answer and never a
//! standing, so a page cannot forget the loading or the refused case: the library draws "Loading…" until every
//! answer has come and, when the server was not reached and an answer is still missing, the words and a "Try again"
//! press. An answer already held stays shown through a lost connection.
//!
//! The runtime holds the newest answer to each question, as `Computes::Server { newest }` does for a page that
//! writes, and listens to the questions as the store's source with nothing to send. Offline, it waits for the
//! network; "Try again", and the network's return, ask again. [`Reads`] is that runtime, a [`Program`] and a
//! [`Hosted`] one, for an app to export.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Display;
use std::marker::PhantomData;
use std::rc::Rc;

use prodrome_json::{At as Json, FromJson, Refused};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::gap::TRY_AGAIN;
use crate::host::Hosted;
use crate::kit::{Reading, button, para};
use crate::node::{Node, Tag, el};
use crate::page::{Heard, Input, Reply, Slot, Syncing, is_store};
use crate::program::Program;
use crate::replica::Reach;
use crate::subs::Subs;
use crate::{At, Frontier, Kinded};

/// A question the server answers, by its name, with the type of the answer.
pub trait Question: 'static {
    const NAME: &'static str;
    type Answer: DeserializeOwned + Clone + 'static;
}

/// A question as a type: `question!(Added, "added", u64)`.
#[macro_export]
macro_rules! question {
    ($name:ident, $text:expr, $answer:ty) => {
        struct $name;
        impl $crate::reads::Question for $name {
            const NAME: &'static str = $text;
            type Answer = $answer;
        }
    };
}

/// What a person sees while an answer is missing and the server was not reached.
pub const NO_ANSWER: &str = "The answer did not come. Check the connection and try again.";

/// The newest answer to each question, as the server last said it, and whether it was reached.
#[derive(Debug, Clone, PartialEq)]
pub struct Newest {
    values: BTreeMap<String, Value>,
    reach: Reach,
}

impl Default for Newest {
    fn default() -> Self {
        Self {
            values: BTreeMap::new(),
            reach: Reach::Online,
        }
    }
}

impl Newest {
    /// The server answered: each answer replaces the one before it, and the server is reached.
    pub fn hear(&mut self, values: BTreeMap<String, Value>) {
        self.values.extend(values);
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

    fn standing<Q: Question>(&self) -> Reading<Q::Answer> {
        match (self.values.get(Q::NAME), self.reach) {
            (Some(value), _) => match serde_json::from_value(value.clone()) {
                Ok(v) => Reading::Val { v },
                Err(e) => Reading::Error { e: e.to_string() },
            },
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
    asks: BTreeSet<&'static str>,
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
pub fn read<Q: Question>(_: Q) -> Read<Q::Answer> {
    Read {
        asks: BTreeSet::from([Q::NAME]),
        stand: Rc::new(Newest::standing::<Q>),
    }
}

impl<T: 'static> Read<T> {
    /// The questions the read asks.
    #[must_use]
    pub const fn questions(&self) -> &BTreeSet<&'static str> {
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
            asks: self.asks.union(&other.asks).copied().collect(),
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
    pub view: fn(&T) -> Node<Void>,
}

/// A page of what the server answers.
#[must_use]
pub const fn page<T>(reads: Read<T>, view: fn(&T) -> Node<Void>) -> Page<T> {
    Page { reads, view }
}

/// An app's page of reads, as a type the runtime can name.
pub trait Defines: 'static {
    type T: Clone + 'static;
    fn page() -> Page<Self::T>;
}

/// An act a page of reads cannot make: the page has nothing to press but "Try again", which is the library's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub enum Void {}

impl FromJson for Void {
    fn read(_: Json<'_>) -> Result<Self, Refused> {
        Err(Refused::message(
            &"a page of reads takes no input of its own" as &dyn Display,
        ))
    }
}

impl Frontier for Void {
    fn at(&self) -> Option<&At> {
        match *self {}
    }
}

impl Kinded for Void {
    fn kind(&self) -> &'static str {
        match *self {}
    }
}

/// The runtime of a page of reads.
pub struct Reads<D>(PhantomData<D>);

#[derive(Clone)]
pub enum Msg {
    Heard(Heard<BTreeMap<String, Value>>),
    Again,
}

impl<D: Defines> Program for Reads<D> {
    type Model = Newest;
    type Msg = Msg;
    type Effect = Void;
    type Flags = ();
    type Slot = Slot<Void>;
    type Sub = Syncing<Void>;

    fn init((): ()) -> (Newest, Vec<Void>) {
        (Newest::default(), Vec::new())
    }

    fn update(newest: &mut Newest, msg: Msg) -> Vec<Void> {
        match msg {
            Msg::Heard(Heard::Took(values)) => newest.hear(values),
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

    fn subscriptions(newest: &Newest) -> Subs<Slot<Void>, Syncing<Void>> {
        let sub = match newest.reach {
            Reach::Online => Syncing::Send {
                objects: Vec::new(),
                readings: D::page()
                    .reads
                    .questions()
                    .iter()
                    .map(|name| (*name).to_owned())
                    .collect(),
            },
            Reach::Offline => Syncing::Wait,
        };
        Subs::new().with(Slot::Store, sub)
    }
}

/// What the store's source answers: each question's value, and nothing else a page of reads wants.
#[derive(serde::Deserialize)]
struct Answers {
    #[serde(default)]
    values: BTreeMap<String, Valued>,
}

#[derive(serde::Deserialize)]
struct Valued {
    value: Value,
}

impl<D: Defines> Hosted for Reads<D> {
    type Told = Void;
    fn told(effect: Void, _: impl FnMut(Slot<Void>) -> crate::Handle) -> Void {
        effect
    }

    type Input = Input<Void>;
    fn input(
        input: Input<Void>,
        ask: impl FnOnce(crate::Handle) -> Option<Slot<Void>>,
    ) -> Option<Msg> {
        match input.heard() {
            Ok((handle, heard)) => is_store(ask(handle).as_ref()).then_some(Msg::Heard(heard)),
            Err(never) => match never {},
        }
    }

    type Reply = Reply<Void>;
    fn reply(
        reply: Reply<Void>,
        text: Vec<u8>,
        ask: impl FnOnce(crate::Handle) -> Option<Slot<Void>>,
    ) -> Option<Msg> {
        match reply.stored() {
            // An answer that does not read is no answer: the server was not reached.
            Ok(handle) => is_store(ask(handle).as_ref()).then(|| {
                Msg::Heard(serde_json::from_slice::<Answers>(&text).map_or(
                    Heard::Unreached,
                    |answers| {
                        Heard::Took(
                            answers
                                .values
                                .into_iter()
                                .map(|(name, valued)| (name, valued.value))
                                .collect(),
                        )
                    },
                ))
            }),
            Err(never) => match never {},
        }
    }
}
