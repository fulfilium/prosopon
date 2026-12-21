//! A page whose act returns an [`Update`], and the runtime that runs it as a [`Program`].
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
//! moved into the runtime by [`Page::init`], [`Page::act`] sees only what the page reads, and a host that holds the
//! runtime cannot reach the replica either.
//!
//! ```compile_fail,E0616
//! use viewtree::page::{Model, Page};
//! use viewtree::replica::Store;
//! use viewtree::state::{ObjectKey, Parts};
//!
//! // A host, or a page, that tried to post a write itself would need the store's object for it.
//! fn post<G: Page>(model: &Model<G>, key: &ObjectKey) -> <<G::State as Parts>::Store as Store>::Object {
//!     G::State::store(&model.0.replica).object(key).unwrap()
//! }
//! ```

use std::convert::Infallible;
use std::marker::PhantomData;

use crate::node::{Node, Tag, el, text};
use crate::program::Program;
use crate::replica::{Reach, Store, Writes};
use crate::state::{Known, Parts, Update};
use crate::subs::Subs;

/// A page: what it reads, what the person and the world do, and the world effects it asks.
pub trait Page: 'static {
    type State: Parts;
    /// The person's acts and the world's.
    type Act: Clone + 'static;
    /// What the page asks of the world. A write is not one: the runtime sends writes.
    type Effect: Asking;
    type Flags;

    /// The replica: the store, and for each shared part whether the tab or the server computes it.
    fn init(flags: Self::Flags) -> (<Self::State as Parts>::Replica, Vec<Self::Effect>);
    fn act(known: &Known<Self::State>, act: Self::Act) -> (Update<Self::State>, Vec<Self::Effect>);
    fn view(known: &Known<Self::State>) -> Node<Self::Act>;
    /// The instant on the page's clock, as the page last heard it, which a write is sealed at.
    fn now(known: &Known<Self::State>) -> u64;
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
    /// The network is back.
    Online,
}

/// A source the runtime listens to: the answer to one of the page's asks, or the store.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Slot<A> {
    Asked(A),
    Store,
}

type Of<G> = <<G as Page>::State as Parts>::Store;
type Ask<G> = <<G as Page>::Effect as Asking>::Ask;

pub enum Msg<G: Page> {
    Act(G::Act),
    Store(Heard<<Of<G> as Store>::Answer>),
}

// By hand: a derive would ask `G` itself to be `Clone`.
impl<G: Page> Clone for Msg<G> {
    fn clone(&self) -> Self {
        match self {
            Self::Act(act) => Self::Act(act.clone()),
            Self::Store(heard) => Self::Store(heard.clone()),
        }
    }
}

pub struct Running<G: Page> {
    known: Known<G::State>,
    replica: <G::State as Parts>::Replica,
    reach: Reach,
    /// What the source sends, kept with the reading it was made with.
    syncing: Syncing<<Of<G> as Store>::Object>,
}

impl<G: Page> Clone for Running<G> {
    fn clone(&self) -> Self {
        Self {
            known: self.known.clone(),
            replica: self.replica.clone(),
            reach: self.reach,
            syncing: self.syncing.clone(),
        }
    }
}

enum Life<G: Page> {
    Running(Running<G>),
    /// The replica failed; nothing more is read or sent.
    Broke {
        words: String,
    },
}

/// The runtime's model of a page. Its replica is its own.
pub struct Model<G: Page>(Life<G>);

impl<G: Page> Clone for Model<G> {
    fn clone(&self) -> Self {
        Self(match &self.0 {
            Life::Running(running) => Life::Running(running.clone()),
            Life::Broke { words } => Life::Broke {
                words: words.clone(),
            },
        })
    }
}

impl<G: Page> Model<G> {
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

impl<G: Page> Running<G> {
    /// Reads the shared parts again from the replica, and what to send.
    fn refresh(&mut self) -> Result<(), String> {
        <G::State as Parts>::read(&self.replica, &mut self.known, self.reach)?;
        let store = <G::State as Parts>::store(&self.replica);
        self.syncing = match self.reach {
            Reach::Online => Syncing::Send {
                objects: Writes::of(store)?.outbox(store)?,
                readings: <G::State as Parts>::readings(&self.replica)?,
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
                    match <G::State as Parts>::shared_event(event) {
                        Some(write) => {
                            <G::State as Parts>::store_mut(&mut self.replica).seal(write, at)?;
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
                        match <G::State as Parts>::join(&mut replica, &answer) {
                            Ok(()) => {
                                self.replica = replica;
                                Reach::Online
                            }
                            Err(_) => Reach::Offline,
                        }
                    }
                    Heard::Online => Reach::Online,
                    Heard::Unreached => Reach::Offline,
                };
                self.refresh()?;
                Ok(Vec::new())
            }
        }
    }
}

/// The program a [`Page`] runs as.
pub struct Paged<G>(PhantomData<G>);

impl<G: Page> Program for Paged<G> {
    type Model = Model<G>;
    type Msg = Msg<G>;
    type Effect = G::Effect;
    type Flags = G::Flags;
    type Slot = Slot<Ask<G>>;
    type Sub = Syncing<<Of<G> as Store>::Object>;

    fn init(flags: G::Flags) -> (Model<G>, Vec<G::Effect>) {
        let (replica, effects) = G::init(flags);
        let mut running = Running {
            known: Default::default(),
            replica,
            reach: Reach::Online,
            syncing: Syncing::Wait,
        };
        let life = match running.refresh() {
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
            Life::Running(running) => G::view(&running.known).map(Msg::Act),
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
/// `Store` slot: `{"type": "Stored", "ask"}` with the store's answer as its text, `{"type": "Unreached", "ask"}`, and
/// `{"type": "Online", "ask"}`. A page's own inputs must not use those three names.
#[cfg(feature = "host")]
mod hosted {
    use prodrome_json::{At as Json, FromJson, Refused};
    use serde::Serialize;

    use super::{Ask, Asking, Heard, Msg, Page, Paged, Slot};
    use crate::host::Hosted;
    use crate::replica::Store;
    use crate::state::Parts;
    use crate::{At, Frontier, Handle, Kinded};

    pub trait HostedPage:
        Page<
            Flags: FromJson,
            Effect: Asking<Ask: Kinded>,
            State: Parts<Store: Store<Object: Serialize, Answer: FromJson>>,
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
        Online { ask: Handle },
    }

    #[derive(FromJson)]
    #[serde(tag = "type")]
    enum Stored {
        Stored { ask: Handle },
    }

    /// An input of the store's source, or of the page's.
    pub enum Input<I> {
        Unreached(Handle),
        Online(Handle),
        Page(I),
    }

    /// The store's answer, or a reply of the page's.
    pub enum Reply<R> {
        Store(Handle),
        Page(R),
    }

    impl<I: FromJson> FromJson for Input<I> {
        fn read(at: Json<'_>) -> Result<Self, Refused> {
            at.read::<Said>()
                .map(|said| match said {
                    Said::Unreached { ask } => Self::Unreached(ask),
                    Said::Online { ask } => Self::Online(ask),
                })
                .or_else(|_| at.read().map(Self::Page))
        }
    }

    impl<R: FromJson> FromJson for Reply<R> {
        fn read(at: Json<'_>) -> Result<Self, Refused> {
            at.read::<Stored>()
                .map(|Stored::Stored { ask }| Self::Store(ask))
                .or_else(|_| at.read().map(Self::Page))
        }
    }

    impl<I: Frontier> Frontier for Input<I> {
        fn at(&self) -> Option<&At> {
            match self {
                Self::Unreached(_) | Self::Online(_) => None,
                Self::Page(input) => input.at(),
            }
        }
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
            let (handle, heard) = match input {
                Input::Unreached(handle) => (handle, Heard::Unreached),
                Input::Online(handle) => (handle, Heard::Online),
                Input::Page(input) => {
                    return G::input(input, |handle| page(ask(handle))).map(Msg::Act);
                }
            };
            matches!(ask(handle), Some(Slot::Store)).then_some(Msg::Store(heard))
        }

        type Reply = Reply<G::Reply>;
        fn reply(
            reply: Self::Reply,
            text: Vec<u8>,
            ask: impl FnOnce(Handle) -> Option<Slot<Ask<G>>>,
        ) -> Option<Msg<G>> {
            match reply {
                // An answer that does not read is no answer: the store was not reached, and the source waits to send again.
                Reply::Store(handle) => match ask(handle) {
                    Some(Slot::Store) => Some(Msg::Store(
                        prodrome_json::from_slice(&text).map_or(Heard::Unreached, Heard::Took),
                    )),
                    Some(Slot::Asked(_)) | None => None,
                },
                Reply::Page(reply) => {
                    G::reply(reply, text, |handle| page(ask(handle))).map(Msg::Act)
                }
            }
        }
    }
}
