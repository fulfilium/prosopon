//! A page whose act returns an [`Update`], and the runtime that runs it as a [`Program`].
//!
//! A [`Page`] names no store and no clock: what it reads, what the person and the world do, and the effects it asks.
//! A page that writes also implements [`Writes`], which holds the replica and the clock a write is sealed at, and
//! only a page that writes is run here as [`Paged`].
//!
//! The runtime owns the replica of the page's shared parts: the store they are written to, and who computes each.
//! An event of a view or device part is applied to what the page reads at once; an event of a shared part is sealed
//! into the store, and what the page reads of each shared part is its reading, with the [`Standing`] of each of the
//! person's own writes. The runtime keeps what each [`Holder`] has equal to what the page has, as one source of its own
//! for each holder that the store speaks to, `Store`: the source is the letter to that holder and the readings it is
//! asked for. A write starts it, the holder's answer or a change of reach starts it again, and nothing else does. A
//! source is no press's effect, so sending never draws a control busy.
//!
//! The page's newest [`Update::undoable`] writes are a source too, `Undo`, for as long as they stand: no holder has
//! refused one of them, and the page has written none of their rows again. A host draws its words with an Undo for as
//! long as it shows a notice, and takes the notice away when the source stops. A press writes the inverses, as writes
//! like any other, so what becomes of an undo is read as a [`Standing`] too.
//!
//! A page's effects are its own type, and nothing the page is given holds a write it could send: the replica is
//! moved into the runtime by [`Writes::replica`], [`Page::act`] sees only what the page reads, and a host that holds the
//! runtime cannot reach the replica either.
//!
//! ```compile_fail,E0616
//! use viewtree::page::{Model, Writes};
//! use viewtree::replica::Store;
//! use viewtree::state::Shared;
//!
//! // A host, or a page, that tried to post a write itself would need the store's letters that carry it.
//! fn post<G: Writes>(model: &Model<G>) -> Vec<<<G::State as Shared>::Store as Store>::Letter> {
//!     G::State::store(&model.0.replica).letters().unwrap().into_values().collect()
//! }
//! ```

use std::collections::{BTreeMap, BTreeSet};
use std::convert::Infallible;
use std::marker::PhantomData;

use crate::gap::foot;
use crate::node::{Node, Tag, text};
use crate::part::el;
use crate::part_view as view;
use crate::program::Program;
use crate::replica::{self, Reach, Store};
use crate::state::{Change, Holder, Known, ObjectKey, Parts, Shared, Standing, Undoable, Update};
use crate::subs::Subs;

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

/// The letter to send to a holder and the readings to ask it for, answered with what the page lacks, or, while the
/// holder is out of reach, a wait for the network. A letter with no write in it is a read of what the holder has, so that
/// what other devices write is heard.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "host", derive(serde::Serialize, ts_rs::TS))]
#[cfg_attr(feature = "host", serde(tag = "type"))]
pub enum Syncing<L> {
    Send { letter: L, readings: Vec<String> },
    Wait,
}

/// The offer to undo the page's newest undoable writes, in the words the page gave them.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "host", derive(serde::Serialize, ts_rs::TS))]
#[cfg_attr(feature = "host", serde(tag = "type"))]
pub struct Undo {
    pub words: String,
}

/// What the runtime listens to for a page that writes: its store, or a press on Undo.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "host", derive(serde::Serialize, ts_rs::TS))]
#[cfg_attr(feature = "host", serde(untagged))]
pub enum Source<L> {
    Store(Telling<L>),
    Undo(Undo),
}

/// What to say to one holder of the page's store.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "host", derive(serde::Serialize, ts_rs::TS))]
pub struct Telling<L> {
    pub holder: Holder,
    #[cfg_attr(feature = "host", serde(flatten))]
    pub syncing: Syncing<L>,
}

/// What the source of a holder says.
#[derive(Debug, Clone, PartialEq)]
pub enum Heard<A> {
    /// The holder answered.
    Took(A),
    /// The holder did not answer.
    Unreached,
    /// The holder answered that it will not, in these words.
    Refused(String),
    /// The network is back.
    Online,
}

/// A source the runtime listens to: the answer to one of the page's asks, a holder of the store, or a press on the Undo of the
/// writes of those names.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Slot<A> {
    Asked(A),
    Store(Holder),
    Undo(Vec<ObjectKey>),
}

type Of<G> = <<G as Page>::State as Shared>::Store;
type Ask<G> = <<G as Page>::Effect as Asking>::Ask;

pub enum Msg<G: Writes> {
    Act(G::Act),
    Store(Holder, Heard<<Of<G> as Store>::Answer>),
    /// The person pressed Undo.
    Undo,
}

// By hand: a derive would ask `G` itself to be `Clone`.
impl<G: Writes> Clone for Msg<G> {
    fn clone(&self) -> Self {
        match self {
            Self::Act(act) => Self::Act(act.clone()),
            Self::Store(from, heard) => Self::Store(from.clone(), heard.clone()),
            Self::Undo => Self::Undo,
        }
    }
}

/// The newest undoable writes, and the store's name for each.
#[derive(Clone)]
struct Offered<W> {
    keys: Vec<ObjectKey>,
    undoable: Undoable<W>,
}

pub struct Running<G: Writes> {
    known: Known<G::State>,
    replica: <G::State as Shared>::Replica,
    /// The holders that cannot be reached.
    away: BTreeSet<Holder>,
    /// The person's writes that have not settled.
    unanswered: BTreeSet<ObjectKey>,
    /// The person's writes that the device has.
    kept: BTreeSet<ObjectKey>,
    /// Why the device took nothing when it was last asked, while it lacks one of them.
    unkept: Option<String>,
    /// What each holder is told, kept with the reading it was made with.
    telling: BTreeMap<Holder, Syncing<<Of<G> as Store>::Letter>>,
    /// What the person can undo; `None` once it no longer stands.
    offered: Option<Offered<<G::State as Parts>::Write>>,
}

impl<G: Writes> Clone for Running<G> {
    fn clone(&self) -> Self {
        Self {
            known: self.known.clone(),
            replica: self.replica.clone(),
            away: self.away.clone(),
            unanswered: self.unanswered.clone(),
            kept: self.kept.clone(),
            unkept: self.unkept.clone(),
            telling: self.telling.clone(),
            offered: self.offered.clone(),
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
    /// The connection is to the others. A device that keeps nothing says so in `unkept`.
    fn reach(&self) -> Reach {
        let others = |holder: &Holder| match holder {
            Holder::Device => false,
            Holder::Other(_) => true,
        };
        if self.away.iter().any(others) {
            Reach::Offline
        } else {
            Reach::Online
        }
    }

    /// Reads the shared parts again from the replica, what to send, and whether the undoable writes still stand.
    fn refresh(&mut self) -> Result<(), String> {
        let reach = self.reach();
        <G::State as Shared>::read(&self.replica, &mut self.known, reach)?;
        let store = <G::State as Shared>::store(&self.replica);
        let writes = replica::Writes::of(store)?;
        self.offered = self.offered.take().filter(|offered| {
            writes.stand(&offered.keys, |write| offered.undoable.touched_by(write))
        });
        self.unanswered = writes.that(|standing| !standing.settled());
        self.kept = writes.that(Standing::kept);
        let lost = !writes.that(|standing| !standing.saved()).is_empty();
        self.unkept = self.unkept.take().filter(|_| lost);
        let tell = |(holder, letter)| {
            let syncing = if self.away.contains(&holder) {
                Syncing::Wait
            } else {
                let readings = match holder {
                    // The device computes nothing.
                    Holder::Device => Vec::new(),
                    Holder::Other(_) => <G::State as Shared>::readings(&self.replica),
                };
                Syncing::Send { letter, readings }
            };
            (holder, syncing)
        };
        self.telling = store.letters()?.into_iter().map(tell).collect();
        Ok(())
    }

    fn seal(&mut self, write: &<G::State as Parts>::Write, at: u64) -> Result<ObjectKey, String> {
        <G::State as Shared>::store_mut(&mut self.replica).seal(write, at)
    }

    fn update(&mut self, msg: Msg<G>) -> Result<Vec<G::Effect>, String> {
        match msg {
            Msg::Act(act) => {
                let (Update(changes), effects) = G::act(&self.known, act);
                let mut sealed = false;
                for change in changes {
                    // The changes are in order, so a write after a reading of the clock is sealed at that reading.
                    let at = G::now(&self.known);
                    match change {
                        Change::Event(event) => match <G::State as Shared>::shared_event(&event) {
                            Some(write) => {
                                self.seal(write, at)?;
                                sealed = true;
                            }
                            None => <G::State as Parts>::apply(&mut self.known, &event),
                        },
                        Change::Undoable(undoable) => {
                            let keys = undoable
                                .writes
                                .iter()
                                .map(|(write, _)| self.seal(write, at))
                                .collect::<Result<_, _>>()?;
                            self.offered = Some(Offered { keys, undoable });
                            sealed = true;
                        }
                    }
                }
                // An act that wrote nothing, such as a typed letter, changes nothing that is read from the store.
                if sealed {
                    self.refresh()?;
                }
                Ok(effects)
            }
            Msg::Undo => {
                let at = G::now(&self.known);
                let undone = self.offered.take().map(|offered| offered.undoable.writes);
                for (_, inverse) in undone.into_iter().flatten().rev() {
                    self.seal(&inverse, at)?;
                }
                self.refresh()?;
                Ok(Vec::new())
            }
            Msg::Store(from, heard) => {
                let reach = match heard {
                    // The holder answered. An answer the replica cannot take is read as no answer, so the source waits and
                    // sends again, and the replica keeps what it held.
                    Heard::Took(answer) => {
                        let mut replica = self.replica.clone();
                        match <G::State as Shared>::join(&mut replica, &from, &answer) {
                            Ok(()) => {
                                self.replica = replica;
                                Reach::Online
                            }
                            Err(_) => Reach::Offline,
                        }
                    }
                    Heard::Online => Reach::Online,
                    Heard::Unreached => Reach::Offline,
                    Heard::Refused(words) => {
                        if from == Holder::Device {
                            self.unkept = Some(words);
                        }
                        Reach::Offline
                    }
                };
                match reach {
                    Reach::Online => self.away.remove(&from),
                    Reach::Offline => self.away.insert(from),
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
    type Sub = Source<<Of<G> as Store>::Letter>;

    fn init(flags: G::Flags) -> (Model<G>, Vec<G::Effect>) {
        let mut running = Running {
            known: Default::default(),
            replica: G::replica(&flags),
            away: BTreeSet::new(),
            unanswered: BTreeSet::new(),
            kept: BTreeSet::new(),
            unkept: None,
            telling: BTreeMap::new(),
            offered: None,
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
                foot(&running.unanswered, &running.kept, running.unkept.as_deref(), running.reach()),
            ] },
            Life::Broke { words } => el(Tag::P).child(text(words.clone())).node(),
        }
    }

    fn unanswered(model: &Model<G>) -> BTreeSet<ObjectKey> {
        match &model.0 {
            Life::Running(running) => running.unanswered.clone(),
            Life::Broke { .. } => BTreeSet::new(),
        }
    }

    fn subscriptions(model: &Model<G>) -> Subs<Self::Slot, Self::Sub> {
        match &model.0 {
            Life::Running(running) => {
                let told = running.telling.iter().map(|(holder, syncing)| {
                    let (holder, syncing) = (holder.clone(), syncing.clone());
                    let slot = Slot::Store(holder.clone());
                    (slot, Source::Store(Telling { holder, syncing }))
                });
                let undo = running.offered.as_ref().map(|offered| {
                    let words = offered.undoable.words.clone();
                    (
                        Slot::Undo(offered.keys.clone()),
                        Source::Undo(Undo { words }),
                    )
                });
                told.chain(undo).collect()
            }
            Life::Broke { .. } => Subs::new(),
        }
    }
}

#[cfg(feature = "host")]
pub use hosted::{HostedPage, Input, Pressed, Reply};

/// A page a host drives over JSON. The store's source talks in three inputs of its own, named by the handle of the
/// `Store` slot: `{"type": "Stored", "ask", "at", "whose"}` (the instant it was heard, in milliseconds since the
/// epoch, and `"Person"` when only the person writes to that store, else `"Outside"`) with the holder's answer as its
/// text, `{"type": "Unreached", "ask"}`, `{"type": "Refused", "ask", "words"}` (the holder, or what carries to it, took
/// nothing of the letter, and says why) and `{"type": "Online", "ask"}`. A press on Undo is `{"type": "Undo", "ask"}`, with
/// the handle of the `Undo` slot. A page's own inputs must not use those five names.
#[cfg(feature = "host")]
mod hosted {
    use prodrome_json::{At as Json, FromJson, Refused};
    use serde::Serialize;

    use super::{Ask, Asking, Heard, Msg, Paged, Slot, Writes};
    use crate::host::Hosted;
    use crate::program::Whose;
    use crate::replica::Store;
    use crate::state::{Holder, Shared};
    use crate::{Answerable, Frontier, Handle, Kinded, ReadAt};

    pub trait HostedPage:
        Writes<
            Flags: FromJson,
            Effect: Asking<Ask: Kinded>,
            State: Shared<Store: Store<Letter: Serialize, Answer: FromJson>>,
        >
    {
        type Told: Serialize + Answerable;
        fn told(effect: Self::Effect, ask: impl FnMut(Ask<Self>) -> Handle) -> Self::Told;
        type Input: FromJson + Frontier;
        fn input(
            input: Self::Input,
            ask: impl FnOnce(Handle) -> Option<Ask<Self>>,
        ) -> Option<Self::Act>;
        type Reply: FromJson + Frontier;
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
                Self::Store(_) => "Store",
                Self::Undo(_) => "Undo",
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
        Stored { ask: Handle, at: i64, whose: Whose },
    }

    /// An input of the store's source, or of the page's.
    pub enum Input<I> {
        Unreached(Handle),
        Refused(Handle, String),
        Online(Handle),
        Page(I),
    }

    #[derive(FromJson)]
    #[serde(tag = "type")]
    enum Press {
        Undo { ask: Handle },
    }

    /// A press on Undo, or an input of the page's own.
    pub enum Pressed<I> {
        Undo(Handle),
        Page(I),
    }

    impl<I: FromJson> FromJson for Pressed<I> {
        fn read(at: Json<'_>) -> Result<Self, Refused> {
            at.read::<Press>()
                .map(|Press::Undo { ask }| Self::Undo(ask))
                .or_else(|_| at.read().map(Self::Page))
        }
    }

    impl<I: Frontier> Frontier for Pressed<I> {
        fn at(&self) -> ReadAt {
            match self {
                Self::Undo(_) => ReadAt::Unsaid,
                Self::Page(input) => input.at(),
            }
        }
    }

    /// The store's answer, or a reply of the page's.
    pub enum Reply<R> {
        Store(Handle, i64, Whose),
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
                .map(|Stored::Stored { ask, at, whose }| Self::Store(ask, at, whose))
                .or_else(|_| at.read().map(Self::Page))
        }
    }

    impl<I: Frontier> Frontier for Input<I> {
        fn at(&self) -> ReadAt {
            match self {
                // The network speaks here, or a holder that says nothing of what it has, so the source has not loaded.
                Self::Unreached(_) | Self::Refused(..) | Self::Online(_) => ReadAt::Unread,
                Self::Page(input) => input.at(),
            }
        }
    }

    impl<R: Frontier> Frontier for Reply<R> {
        fn at(&self) -> ReadAt {
            match self {
                Self::Store(_, _, whose) => ReadAt::reading(None, *whose),
                Self::Page(reply) => reply.at(),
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
                Self::Store(handle, at, _) => Ok((handle, at)),
                Self::Page(reply) => Err(reply),
            }
        }
    }

    /// The holder whose slot it is.
    pub(crate) fn holder<A>(slot: Option<Slot<A>>) -> Option<Holder> {
        match slot {
            Some(Slot::Store(holder)) => Some(holder),
            Some(Slot::Asked(_) | Slot::Undo(_)) | None => None,
        }
    }

    /// The page's own ask a handle names; none for the runtime's own slots.
    fn page<A>(slot: Option<Slot<A>>) -> Option<A> {
        match slot {
            Some(Slot::Asked(ask)) => Some(ask),
            Some(Slot::Store(_) | Slot::Undo(_)) | None => None,
        }
    }

    impl<G: HostedPage> Hosted for Paged<G> {
        type Told = G::Told;
        fn told(effect: G::Effect, mut ask: impl FnMut(Slot<Ask<G>>) -> Handle) -> G::Told {
            G::told(effect, |asked| ask(Slot::Asked(asked)))
        }

        type Input = Input<Pressed<G::Input>>;
        fn input(
            input: Self::Input,
            ask: impl FnOnce(Handle) -> Option<Slot<Ask<G>>>,
        ) -> Option<Msg<G>> {
            match input.heard() {
                Ok((handle, heard)) => Some(Msg::Store(holder(ask(handle))?, heard)),
                Err(Pressed::Undo(handle)) => {
                    matches!(ask(handle), Some(Slot::Undo(_))).then_some(Msg::Undo)
                }
                Err(Pressed::Page(input)) => {
                    G::input(input, |handle| page(ask(handle))).map(Msg::Act)
                }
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
                Ok((handle, _)) => {
                    let heard =
                        prodrome_json::from_slice(&text).map_or(Heard::Unreached, Heard::Took);
                    Some(Msg::Store(holder(ask(handle))?, heard))
                }
                Err(reply) => G::reply(reply, text, |handle| page(ask(handle))).map(Msg::Act),
            }
        }
    }
}
