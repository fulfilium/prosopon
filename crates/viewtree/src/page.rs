//! A page whose act returns an [`Update`], and the runtime that runs it as a [`Program`].
//!
//! The runtime owns the replica of the page's shared part. An event of a view or device part is applied to what
//! the page reads at once; an event of the shared part is sealed into the replica, and what the page reads of that
//! part is the replica's reading, with a [`Gap`] for each of the person's own writes the store has not taken. The
//! runtime keeps that part equal to the store of record as one of its own sources, `Store`, beside the page's: the
//! source is the writes not yet taken, sent to a store that answers with what it holds, and it holds no writes when
//! the page has none to send. A write starts it, the store's answer or a change of reach starts it again, and nothing
//! else does; a host that serves it asks again after a pause, so a write another device made is heard. A source is no
//! press's effect, so sending never draws a control busy.
//!
//! A page's effects are its own type, and nothing the page is given holds a write it could send: the replica is
//! moved into the runtime by [`Page::init`], [`Page::act`] sees only what the page reads, and a host that holds the
//! runtime cannot reach the replica either.
//!
//! ```compile_fail,E0616
//! use viewtree::page::{Model, Page, Replica};
//! use viewtree::state::ObjectKey;
//!
//! // A host, or a page, that tried to post a write itself would need the replica's object for it.
//! fn post<G: Page>(model: &Model<G>, key: &ObjectKey) -> <G::Replica as Replica>::Object {
//!     model.0.replica.object(key).unwrap()
//! }
//! ```

use std::collections::{BTreeMap, BTreeSet};
use std::marker::PhantomData;

use crate::node::{Node, Tag, el, text};
use crate::program::Program;
use crate::state::{Gap, Known, KnownPart, ObjectKey, Part, Parts, Unsettled, Update};
use crate::subs::Subs;

/// What a replica reads of its part: the value with the person's own writes in it, and where each of those writes
/// stands against the store of record's last word.
pub struct Reading<P: Part> {
    pub value: P::Value,
    /// The person's own writes: the row each is about, and when it was sealed on the page's clock.
    pub own: BTreeMap<ObjectKey, (P::Key, u64)>,
    /// The own writes under the store's frontier.
    pub settled: BTreeSet<ObjectKey>,
    /// The writes the store refused, or that rest on one it refused, in its words.
    pub refused: BTreeMap<ObjectKey, String>,
}

/// What a device holds of a shared part: the store's objects and the person's own writes over them.
pub trait Replica: Clone {
    type Part: Part;
    /// A write as the store takes it.
    type Object: Clone + PartialEq;
    /// What the store sends back.
    type Answer: Clone;
    /// Writes `event` over everything held, at `at` ms on the page's clock.
    ///
    /// # Errors
    /// The event has no write the store could take.
    fn seal(&mut self, event: &<Self::Part as Part>::Event, at: u64) -> Result<(), String>;
    /// # Errors
    /// What is held has no honest reading.
    fn read(&self) -> Result<Reading<Self::Part>, String>;
    /// # Errors
    /// No write of that name is held.
    fn object(&self, key: &ObjectKey) -> Result<Self::Object, String>;
    /// Takes in what the store sent.
    ///
    /// # Errors
    /// The answer is not one this replica can take; it keeps what it held.
    fn join(&mut self, answer: Self::Answer) -> Result<(), String>;
}

/// A page: what it reads, what the person and the world do, and the world effects it asks.
pub trait Page: 'static {
    type State: Parts;
    /// The person's acts and the world's.
    type Act: Clone + 'static;
    /// What the page asks of the world. A write is not one: the runtime sends writes.
    type Effect;
    type Flags;
    type Replica: Replica<Part = <Self::State as Parts>::Shared>;
    /// The page's own listeners to the world, such as a clock.
    type Slot: Ord + Clone;
    type Sub: Clone + PartialEq;

    fn init(flags: Self::Flags) -> (Self::Replica, Vec<Self::Effect>);
    fn act(known: &Known<Self::State>, act: Self::Act) -> (Update<Self::State>, Vec<Self::Effect>);
    fn view(known: &Known<Self::State>) -> Node<Self::Act>;
    /// The instant on the page's clock, as the page last heard it, which a write is sealed at.
    fn now(known: &Known<Self::State>) -> u64;
    fn subscriptions(_known: &Known<Self::State>) -> Subs<Self::Slot, Self::Sub> {
        Subs::new()
    }
}

/// Whether the store of record answered the last send.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    Online,
    Offline,
}

/// The runtime's source: the writes to send, each answered with what the store holds, or, while the store is out of
/// reach, a wait for the network. With no writes to send, `Send` is a read of the store of record. A host serves it
/// again after a pause, so that what other devices write is heard.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "host", derive(serde::Serialize, ts_rs::TS))]
#[cfg_attr(feature = "host", serde(tag = "type"))]
pub enum Syncing<O> {
    Send { objects: Vec<O> },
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

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Slot<S> {
    Page(S),
    Store,
}

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "host", derive(serde::Serialize))]
#[cfg_attr(feature = "host", serde(untagged))]
pub enum Sub<S, O> {
    Page(S),
    Store(Syncing<O>),
}

pub enum Msg<G: Page> {
    Act(G::Act),
    Store(Heard<<G::Replica as Replica>::Answer>),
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

type Object<G> = <<G as Page>::Replica as Replica>::Object;

pub struct Running<G: Page> {
    known: Known<G::State>,
    replica: G::Replica,
    reach: Reach,
    /// The own writes neither settled nor refused, oldest first: the replica's, kept with the reading it gives.
    outbox: Vec<Object<G>>,
}

impl<G: Page> Clone for Running<G> {
    fn clone(&self) -> Self {
        Self {
            known: self.known.clone(),
            replica: self.replica.clone(),
            reach: self.reach,
            outbox: self.outbox.clone(),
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
    /// Reads the shared part again from the replica: its value, the gap of each own write that has not settled,
    /// and the writes to send.
    fn refresh(&mut self) -> Result<(), String> {
        let Reading {
            value,
            own,
            settled,
            refused,
        } = self.replica.read()?;
        let open = own.into_iter().filter(|(key, _)| !settled.contains(key));
        let gap: BTreeMap<_, _> = open
            .map(|(key, (row, at))| {
                let gap = match (refused.get(&key), self.reach) {
                    (Some(words), _) => Gap::Refused {
                        words: words.clone(),
                    },
                    (None, Reach::Online) => Gap::Going,
                    (None, Reach::Offline) => Gap::KeptHere,
                };
                (key, Unsettled { row, at, gap })
            })
            .collect();
        let mut going: Vec<_> = gap
            .iter()
            .filter(|(_, u)| !matches!(u.gap, Gap::Refused { .. }))
            .collect();
        going.sort_by_key(|(_, u)| u.at);
        self.outbox = going
            .into_iter()
            .map(|(key, _)| self.replica.object(key))
            .collect::<Result<_, _>>()?;
        *<G::State as Parts>::shared(&mut self.known) = KnownPart { value, gap };
        Ok(())
    }

    fn update(&mut self, msg: Msg<G>) -> Result<Vec<G::Effect>, String> {
        match msg {
            Msg::Act(act) => {
                let (Update(events), effects) = G::act(&self.known, act);
                let at = G::now(&self.known);
                for event in &events {
                    match <G::State as Parts>::shared_event(event) {
                        Some(write) => self.replica.seal(write, at)?,
                        None => <G::State as Parts>::apply(&mut self.known, event),
                    }
                }
                self.refresh()?;
                Ok(effects)
            }
            Msg::Store(heard) => {
                self.reach = match heard {
                    // The store answered. An answer the replica cannot take is read as no answer, so the source waits and
                    // sends again.
                    Heard::Took(answer) => match self.replica.join(answer) {
                        Ok(()) => Reach::Online,
                        Err(_) => Reach::Offline,
                    },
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
    type Slot = Slot<G::Slot>;
    type Sub = Sub<G::Sub, Object<G>>;

    fn init(flags: G::Flags) -> (Model<G>, Vec<G::Effect>) {
        let (replica, effects) = G::init(flags);
        let mut running = Running {
            known: Default::default(),
            replica,
            reach: Reach::Online,
            outbox: Vec::new(),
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
        let Life::Running(running) = &model.0 else {
            return Subs::new();
        };
        let page = G::subscriptions(&running.known);
        let page = page
            .iter()
            .map(|(slot, sub)| (Slot::Page(slot.clone()), Sub::Page(sub.clone())));
        let store = match running.reach {
            Reach::Online => Syncing::Send {
                objects: running.outbox.clone(),
            },
            Reach::Offline => Syncing::Wait,
        };
        page.chain([(Slot::Store, Sub::Store(store))]).collect()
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

    use super::{Heard, Msg, Page, Paged, Replica, Slot};
    use crate::host::Hosted;
    use crate::{At, Frontier, Handle, Kinded};

    pub trait HostedPage:
        Page<
            Flags: FromJson,
            Slot: Kinded,
            Sub: Serialize,
            Replica: Replica<Object: Serialize, Answer: FromJson>,
        >
    {
        type Told: Serialize;
        fn told(effect: Self::Effect, ask: impl FnMut(Self::Slot) -> Handle) -> Self::Told;
        type Input: FromJson + Frontier;
        fn input(
            input: Self::Input,
            ask: impl FnOnce(Handle) -> Option<Self::Slot>,
        ) -> Option<Self::Act>;
        type Reply: FromJson;
        fn reply(
            reply: Self::Reply,
            text: Vec<u8>,
            ask: impl FnOnce(Handle) -> Option<Self::Slot>,
        ) -> Option<Self::Act>;
    }

    impl<S: Kinded> Kinded for Slot<S> {
        fn kind(&self) -> &'static str {
            match self {
                Self::Page(slot) => slot.kind(),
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
    fn page<S>(slot: Option<Slot<S>>) -> Option<S> {
        match slot {
            Some(Slot::Page(slot)) => Some(slot),
            Some(Slot::Store) | None => None,
        }
    }

    impl<G: HostedPage> Hosted for Paged<G> {
        type Told = G::Told;
        fn told(effect: G::Effect, mut ask: impl FnMut(Slot<G::Slot>) -> Handle) -> G::Told {
            G::told(effect, |slot| ask(Slot::Page(slot)))
        }

        type Input = Input<G::Input>;
        fn input(
            input: Self::Input,
            ask: impl FnOnce(Handle) -> Option<Slot<G::Slot>>,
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
            ask: impl FnOnce(Handle) -> Option<Slot<G::Slot>>,
        ) -> Option<Msg<G>> {
            match reply {
                // An answer that does not read is no answer: the store was not reached, and the source waits to send again.
                Reply::Store(handle) => match ask(handle) {
                    Some(Slot::Store) => Some(Msg::Store(
                        prodrome_json::from_slice(&text).map_or(Heard::Unreached, Heard::Took),
                    )),
                    Some(Slot::Page(_)) | None => None,
                },
                Reply::Page(reply) => {
                    G::reply(reply, text, |handle| page(ask(handle))).map(Msg::Act)
                }
            }
        }
    }
}
