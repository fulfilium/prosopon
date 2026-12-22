//! A page whose act returns an [`Update`], and the runtime that runs it as a [`Program`].
//!
//! A [`Page`] names no store and no clock: what it reads, what the person and the world do, and the effects it asks.
//! A page that writes also implements [`Writes`], which holds the replica and the clock a write is sealed at, and
//! only a page that writes is run here as [`Paged`].
//!
//! The runtime owns the replica of the page's shared parts: the store they are written to, and who computes each.
//! An event of a view or device part is applied to what the page reads at once; an event of a shared part is sealed
//! into the store, and what the page reads of each shared part is its reading, with a [`Gap`](crate::state::Gap) for
//! each of the person's own writes the store of record has not taken. The runtime keeps the store equal to the store
//! of record as one source of its own, `Store`: the source is the writes not yet taken and the readings the server is
//! asked for, sent to a store that answers with what it holds and a value for each reading, and it holds no writes
//! when the page has none to send. A write starts it, the store's answer or a change of reach starts it again, and
//! nothing else does; a host that serves it asks again after a pause, so a write another device made is heard. A
//! source is no press's effect, so sending never draws a control busy.
//!
//! A page's effects are its own type, and nothing the page is given holds a write it could send: the replica is
//! moved into the runtime by [`Writes::replica`], [`Page::act`] sees only what the page reads, and a host that holds the
//! runtime cannot reach the replica either.
//!
//! ```compile_fail,E0616
//! use viewtree::page::{Model, Writes};
//! use viewtree::replica::Store;
//! use viewtree::state::{ObjectKey, Shared};
//!
//! // A host, or a page, that tried to post a write itself would need the store's object for it.
//! fn post<G: Writes>(model: &Model<G>, key: &ObjectKey) -> <<G::State as Shared>::Store as Store>::Object {
//!     G::State::store(&model.0.replica).object(key).unwrap()
//! }
//! ```

use std::convert::Infallible;
use std::marker::PhantomData;

use crate::gap::kept_line;
use crate::node::{Node, Tag, el, text};
use crate::program::Program;
use crate::replica::{self, Reach, Store};
use crate::state::{Known, Parts, Shared, Update};
use crate::subs::Subs;
use crate::view;

/// A page: what it reads, what the person and the world do, and the world effects it asks.
pub trait Page: 'static {
    type State: Parts;
    /// The person's acts and the world's.
    type Act: Clone + 'static;
    /// What the page asks of the world. A write is not one: the runtime sends writes.
    type Effect: Asking;
    type Flags;

    /// The acts the page starts with, and the effects it asks first.
    fn init(flags: Self::Flags) -> (Vec<Self::Act>, Vec<Self::Effect>);
    fn act(known: &Known<Self::State>, act: Self::Act) -> (Update<Self::State>, Vec<Self::Effect>);
    fn view(known: &Known<Self::State>) -> Node<Self::Act>;
}

/// A page that writes: its shared parts have a store, and a write is sealed at an instant.
pub trait Writes: Page<State: Shared> {
    /// The replica: the store, and for each shared part whether the tab or the server computes it.
    fn replica(flags: &Self::Flags) -> <Self::State as Shared>::Replica;
    /// The instant on the page's clock, as the page last heard it, which a write is sealed at.
    fn now(known: &Known<Self::State>) -> u64;
}

/// What an act changes, and the effects it asks.
pub type Step<S, E> = (Update<S>, Vec<E>);

/// A page with writes, as one value: the five things a page says, and nothing else. A type that gives one through
/// [`Expresses`] is a [`Page`] and [`Writes`], and writes neither by hand.
pub struct Writing<S: Shared, A, E: Asking, F> {
    pub init: fn(F) -> (Vec<A>, Vec<E>),
    pub act: fn(&Known<S>, A) -> Step<S, E>,
    pub view: fn(&Known<S>) -> Node<A>,
    pub replica: fn(&F) -> S::Replica,
    /// The instant on the page's clock, as the page last heard it, which a write is sealed at.
    pub now: fn(&Known<S>) -> u64,
}

/// A page with writes, said once: its types, and the [`Writing`] that has its parts.
pub trait Expresses: 'static {
    type State: Shared;
    type Act: Clone + 'static;
    type Effect: Asking;
    type Flags;

    fn page() -> Writing<Self::State, Self::Act, Self::Effect, Self::Flags>;
}

impl<G: Expresses> Page for G {
    type State = G::State;
    type Act = G::Act;
    type Effect = G::Effect;
    type Flags = G::Flags;

    fn init(flags: G::Flags) -> (Vec<G::Act>, Vec<G::Effect>) {
        (G::page().init)(flags)
    }

    fn act(known: &Known<G::State>, act: G::Act) -> (Update<G::State>, Vec<G::Effect>) {
        (G::page().act)(known, act)
    }

    fn view(known: &Known<G::State>) -> Node<G::Act> {
        (G::page().view)(known)
    }
}

impl<G: Expresses> Writes for G {
    fn replica(flags: &G::Flags) -> <G::State as Shared>::Replica {
        (G::page().replica)(flags)
    }

    fn now(known: &Known<G::State>) -> u64 {
        (G::page().now)(known)
    }
}

/// Effects that ask the world, each ask named by an `Ask` the answer comes back under.
pub trait Asking {
    type Ask: Ord + Clone;
}

impl Asking for () {
    type Ask = Infallible;
}

/// The runtime's source: the writes to send and the readings to ask for, each answered with what the store holds,
/// or, while the store is out of reach, a wait for the network. With no writes to send, `Send` is a read of the store
/// of record. A host serves it again after a pause, so that what other devices write is heard.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "host", derive(serde::Serialize, ts_rs::TS))]
#[cfg_attr(feature = "host", serde(tag = "type"))]
pub enum Syncing<O> {
    Send {
        objects: Vec<O>,
        readings: Vec<String>,
    },
    Wait,
}

/// What the store's source says.
#[derive(Debug, Clone, PartialEq)]
pub enum Heard<A> {
    /// The store answered.
    Took(A),
    /// The store did not answer.
    Unreached,
    /// The store answered that it will not, in these words.
    Refused(String),
    /// The network is back.
    Online,
}

/// A source the runtime listens to: the answer to one of the page's asks, or the store.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Slot<A> {
    Asked(A),
    Store,
}

type Of<G> = <<G as Page>::State as Shared>::Store;
type Ask<G> = <<G as Page>::Effect as Asking>::Ask;

pub enum Msg<G: Writes> {
    Act(G::Act),
    Store(Heard<<Of<G> as Store>::Answer>),
}

// By hand: a derive would ask `G` itself to be `Clone`.
impl<G: Writes> Clone for Msg<G> {
    fn clone(&self) -> Self {
        match self {
            Self::Act(act) => Self::Act(act.clone()),
            Self::Store(heard) => Self::Store(heard.clone()),
        }
    }
}

pub struct Running<G: Writes> {
    known: Known<G::State>,
    replica: <G::State as Shared>::Replica,
    reach: Reach,
    /// What the source sends, kept with the reading it was made with.
    syncing: Syncing<<Of<G> as Store>::Object>,
}

impl<G: Writes> Clone for Running<G> {
    fn clone(&self) -> Self {
        Self {
            known: self.known.clone(),
            replica: self.replica.clone(),
            reach: self.reach,
            syncing: self.syncing.clone(),
        }
    }
}

enum Life<G: Writes> {
    Running(Running<G>),
    /// The replica failed; nothing more is read or sent.
    Broke {
        words: String,
    },
}

/// The runtime's model of a page. Its replica is its own.
pub struct Model<G: Writes>(Life<G>);

impl<G: Writes> Clone for Model<G> {
    fn clone(&self) -> Self {
        Self(match &self.0 {
            Life::Running(running) => Life::Running(running.clone()),
            Life::Broke { words } => Life::Broke {
                words: words.clone(),
            },
        })
    }
}

impl<G: Writes> Model<G> {
    /// What the page reads; `Err` with the replica's words once it has failed.
    ///
    /// # Errors
    /// The replica failed.
    pub fn known(&self) -> Result<&Known<G::State>, &str> {
        match &self.0 {
            Life::Running(running) => Ok(&running.known),
            Life::Broke { words } => Err(words),
        }
    }
}

impl<G: Writes> Running<G> {
    /// Reads the shared parts again from the replica, and what to send.
    fn refresh(&mut self) -> Result<(), String> {
        <G::State as Shared>::read(&self.replica, &mut self.known, self.reach)?;
        let store = <G::State as Shared>::store(&self.replica);
        self.syncing = match self.reach {
            Reach::Online => Syncing::Send {
                objects: replica::Writes::of(store)?.outbox(store)?,
                readings: <G::State as Shared>::readings(&self.replica)?,
            },
            Reach::Offline => Syncing::Wait,
        };
        Ok(())
    }

    fn update(&mut self, msg: Msg<G>) -> Result<Vec<G::Effect>, String> {
        match msg {
            Msg::Act(act) => {
                let (Update(events), effects) = G::act(&self.known, act);
                let at = G::now(&self.known);
                for event in &events {
                    match <G::State as Shared>::shared_event(event) {
                        Some(write) => {
                            <G::State as Shared>::store_mut(&mut self.replica).seal(write, at)?;
                        }
                        None => <G::State as Parts>::apply(&mut self.known, event),
                    }
                }
                self.refresh()?;
                Ok(effects)
            }
            Msg::Store(heard) => {
                self.reach = match heard {
                    // The store answered. An answer the replica cannot take is read as no answer, so the source waits and
                    // sends again, and the replica keeps what it held.
                    Heard::Took(answer) => {
                        let mut replica = self.replica.clone();
                        match <G::State as Shared>::join(&mut replica, &answer) {
                            Ok(()) => {
                                self.replica = replica;
                                Reach::Online
                            }
                            Err(_) => Reach::Offline,
                        }
                    }
                    Heard::Online => Reach::Online,
                    Heard::Unreached | Heard::Refused(_) => Reach::Offline,
                };
                self.refresh()?;
                Ok(Vec::new())
            }
        }
    }
}

/// The program a [`Page`] runs as.
pub struct Paged<G>(PhantomData<G>);

impl<G: Writes> Program for Paged<G> {
    type Model = Model<G>;
    type Msg = Msg<G>;
    type Effect = G::Effect;
    type Flags = G::Flags;
    type Slot = Slot<Ask<G>>;
    type Sub = Syncing<<Of<G> as Store>::Object>;

    fn init(flags: G::Flags) -> (Model<G>, Vec<G::Effect>) {
        let mut running = Running {
            known: Default::default(),
            replica: G::replica(&flags),
            reach: Reach::Online,
            syncing: Syncing::Wait,
        };
        let (acts, mut effects) = G::init(flags);
        let started = running.refresh().and_then(|()| {
            acts.into_iter().try_for_each(|act| {
                effects.extend(running.update(Msg::Act(act))?);
                Ok(())
            })
        });
        let life = match started {
            Ok(()) => Life::Running(running),
            Err(words) => Life::Broke { words },
        };
        (Model(life), effects)
    }

    fn update(model: &mut Model<G>, msg: Msg<G>) -> Vec<G::Effect> {
        let Life::Running(running) = &mut model.0 else {
            return Vec::new();
        };
        match running.update(msg) {
            Ok(effects) => effects,
            Err(words) => {
                model.0 = Life::Broke { words };
                Vec::new()
            }
        }
    }

    fn view(model: &Model<G>) -> Node<Msg<G>> {
        match &model.0 {
            Life::Running(running) => view! { Div "root" [
                G::view(&running.known).map(Msg::Act),
                kept_line(<G::State as Shared>::kept_here(&running.known)),
            ] },
            Life::Broke { words } => el(Tag::P).child(text(words.clone())).node(),
        }
    }

    fn subscriptions(model: &Model<G>) -> Subs<Self::Slot, Self::Sub> {
        match &model.0 {
            Life::Running(running) => [(Slot::Store, running.syncing.clone())]
                .into_iter()
                .collect(),
            Life::Broke { .. } => Subs::new(),
        }
    }
}

#[cfg(feature = "host")]
pub use hosted::{HostedPage, Input, Reply};

/// A page a host drives over JSON. The store's source talks in three inputs of its own, named by the handle of the
/// `Store` slot: `{"type": "Stored", "ask", "at"}` (the instant it was heard, in milliseconds since the epoch) with the
/// store's answer as its text, `{"type": "Unreached", "ask"}`, `{"type": "Refused", "ask", "words"}` (the server answered
/// that it will not, in its own words) and `{"type": "Online", "ask"}`. A page's own inputs must not use those four names.
#[cfg(feature = "host")]
mod hosted {
    use prodrome_json::{At as Json, FromJson, Refused};
    use serde::Serialize;

    use super::{Ask, Asking, Heard, Msg, Paged, Slot, Writes};
    use crate::host::Hosted;
    use crate::replica::Store;
    use crate::state::Shared;
    use crate::{At, Frontier, Handle, Kinded};

    pub trait HostedPage:
        Writes<
            Flags: FromJson,
            Effect: Asking<Ask: Kinded>,
            State: Shared<Store: Store<Object: Serialize, Answer: FromJson>>,
        >
    {
        type Told: Serialize;
        fn told(effect: Self::Effect, ask: impl FnMut(Ask<Self>) -> Handle) -> Self::Told;
        type Input: FromJson + Frontier;
        fn input(
            input: Self::Input,
            ask: impl FnOnce(Handle) -> Option<Ask<Self>>,
        ) -> Option<Self::Act>;
        type Reply: FromJson;
        fn reply(
            reply: Self::Reply,
            text: Vec<u8>,
            ask: impl FnOnce(Handle) -> Option<Ask<Self>>,
        ) -> Option<Self::Act>;
    }

    impl<S: Kinded> Kinded for Slot<S> {
        fn kind(&self) -> &'static str {
            match self {
                Self::Asked(ask) => ask.kind(),
                Self::Store => "Store",
            }
        }
    }

    #[derive(FromJson)]
    #[serde(tag = "type")]
    enum Said {
        Unreached { ask: Handle },
        Refused { ask: Handle, words: String },
        Online { ask: Handle },
    }

    #[derive(FromJson)]
    #[serde(tag = "type")]
    enum Stored {
        Stored { ask: Handle, at: i64 },
    }

    /// An input of the store's source, or of the page's.
    pub enum Input<I> {
        Unreached(Handle),
        Refused(Handle, String),
        Online(Handle),
        Page(I),
    }

    /// The store's answer, or a reply of the page's.
    pub enum Reply<R> {
        Store(Handle, i64),
        Page(R),
    }

    impl<I: FromJson> FromJson for Input<I> {
        fn read(at: Json<'_>) -> Result<Self, Refused> {
            at.read::<Said>()
                .map(|said| match said {
                    Said::Unreached { ask } => Self::Unreached(ask),
                    Said::Refused { ask, words } => Self::Refused(ask, words),
                    Said::Online { ask } => Self::Online(ask),
                })
                .or_else(|_| at.read().map(Self::Page))
        }
    }

    impl<R: FromJson> FromJson for Reply<R> {
        fn read(at: Json<'_>) -> Result<Self, Refused> {
            at.read::<Stored>()
                .map(|Stored::Stored { ask, at }| Self::Store(ask, at))
                .or_else(|_| at.read().map(Self::Page))
        }
    }

    impl<I: Frontier> Frontier for Input<I> {
        fn at(&self) -> Option<&At> {
            match self {
                Self::Unreached(_) | Self::Refused(..) | Self::Online(_) => None,
                Self::Page(input) => input.at(),
            }
        }
    }

    impl<I> Input<I> {
        /// What the store's source heard and the handle of its slot, or the page's own input.
        pub(crate) fn heard<X>(self) -> Result<(Handle, Heard<X>), I> {
            match self {
                Self::Unreached(handle) => Ok((handle, Heard::Unreached)),
                Self::Refused(handle, words) => Ok((handle, Heard::Refused(words))),
                Self::Online(handle) => Ok((handle, Heard::Online)),
                Self::Page(input) => Err(input),
            }
        }
    }

    impl<R> Reply<R> {
        /// The handle of the store's slot, which its answer came through, and when it was heard, or the page's own reply.
        pub(crate) fn stored(self) -> Result<(Handle, i64), R> {
            match self {
                Self::Store(handle, at) => Ok((handle, at)),
                Self::Page(reply) => Err(reply),
            }
        }
    }

    /// Whether the slot is the store's.
    pub(crate) const fn is_store<A>(slot: Option<&Slot<A>>) -> bool {
        matches!(slot, Some(Slot::Store))
    }

    /// The page's own ask a handle names; none for the store's.
    fn page<A>(slot: Option<Slot<A>>) -> Option<A> {
        match slot {
            Some(Slot::Asked(ask)) => Some(ask),
            Some(Slot::Store) | None => None,
        }
    }

    impl<G: HostedPage> Hosted for Paged<G> {
        type Told = G::Told;
        fn told(effect: G::Effect, mut ask: impl FnMut(Slot<Ask<G>>) -> Handle) -> G::Told {
            G::told(effect, |asked| ask(Slot::Asked(asked)))
        }

        type Input = Input<G::Input>;
        fn input(
            input: Self::Input,
            ask: impl FnOnce(Handle) -> Option<Slot<Ask<G>>>,
        ) -> Option<Msg<G>> {
            match input.heard() {
                Ok((handle, heard)) => is_store(ask(handle).as_ref()).then_some(Msg::Store(heard)),
                Err(input) => G::input(input, |handle| page(ask(handle))).map(Msg::Act),
            }
        }

        type Reply = Reply<G::Reply>;
        fn reply(
            reply: Self::Reply,
            text: Vec<u8>,
            ask: impl FnOnce(Handle) -> Option<Slot<Ask<G>>>,
        ) -> Option<Msg<G>> {
            match reply.stored() {
                // An answer that does not read is no answer: the store was not reached, and the source waits to send again.
                Ok((handle, _)) => is_store(ask(handle).as_ref()).then(|| {
                    Msg::Store(
                        prodrome_json::from_slice(&text).map_or(Heard::Unreached, Heard::Took),
                    )
                }),
                Err(reply) => G::reply(reply, text, |handle| page(ask(handle))).map(Msg::Act),
            }
        }
    }
}
