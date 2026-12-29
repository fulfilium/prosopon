//! A page whose act returns an [`Update`], and the runtime that runs it as a [`Program`].
//!
//! A [`Page`] names no store and no clock: what it reads, what the person and the world do, and the effects it asks.
//! A page that writes also implements [`Writes`], which holds the replica and the clock a write is sealed at, and
//! only a page that writes is run here as [`Paged`].
//!
//! The runtime owns the replica of the page's shared parts: the store they are written to, and who computes each. An
//! event of a view or device part is applied to what the page reads at once; an event of a shared part is sealed into
//! the store, and what the page reads of each shared part is its reading, with the [`Standing`](crate::state::Standing)
//! of each of the person's own writes. The runtime keeps what each [`Holder`](crate::state::Holder) has equal to what
//! the page has, as one source of its own for each holder that the store speaks to, `Store`: the source is the letter
//! to that holder and what the page needs of it. A write starts it, the holder's answer or a change of reach starts
//! it again, and nothing else does. A source is no press's effect, so sending never draws a control busy.
//!
//! The page's newest [`Update::undoable`] writes are a source too, `Undo`, for as long as they stand: no holder has
//! refused one of them, and the page has written none of their rows again. A host draws its words with an Undo for as
//! long as it shows a notice, and takes the notice away when the source stops. A press writes the inverses, as writes
//! like any other, so what becomes of an undo is read as a [`Standing`](crate::state::Standing) too.
//!
//! Each [`Update::held`] is a source as well, `Waits`, until its wait is over. A host draws its words with an Undo and
//! says when the time is over. It counts only while the page is in view, and a page that is put away says so at once,
//! because it may never run again.
//!
//! A page's effects are its own type, and nothing the page is given holds a write it could send: the replica is
//! moved into the runtime by [`Writes::replica`], [`Page::act`] sees only what the page reads, and a host that holds the
//! runtime cannot reach the replica either ([`crate::live`]).
//!
//! A write that the store cannot seal ends the page: it then shows the store's words, and neither reads nor sends any more.

use std::collections::BTreeSet;
use std::convert::Infallible;
use std::marker::PhantomData;

use crate::gap::pinned;
use crate::live::{self, Live, Source, Spoken};
use crate::node::{Node, Tag, text};
use crate::part::el;
use crate::part_view as view;
use crate::program::Program;
use crate::replica::{End, Store};
use crate::state::{Known, ObjectKey, Parts, Shared, Update};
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
    /// What an act changes. In a page that [`Writes`], a write of it that the store cannot seal ends the page, which then
    /// shows the store's words.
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

/// A source the runtime listens to: the answer to one of the page's asks, or one of its shared parts' own.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Slot<A> {
    Asked(A),
    Live(live::Slot),
}

type Of<G> = <<G as Page>::State as Shared>::Store;
type Ask<G> = <<G as Page>::Effect as Asking>::Ask;

pub enum Msg<G: Writes> {
    Act(G::Act),
    Store(Spoken<<Of<G> as Store>::Answer>),
    /// The person pressed Undo.
    Undo,
    /// A wait ends.
    End(ObjectKey, End),
}

// By hand: a derive would ask `G` itself to be `Clone`.
impl<G: Writes> Clone for Msg<G> {
    fn clone(&self) -> Self {
        match self {
            Self::Act(act) => Self::Act(act.clone()),
            Self::Store(spoken) => Self::Store(spoken.clone()),
            Self::Undo => Self::Undo,
            Self::End(wait, end) => Self::End(wait.clone(), *end),
        }
    }
}

/// The program a [`Page`] runs as: its state while it runs, which is [`Live`], and the page's acts and view.
pub struct Paged<G>(PhantomData<G>);

impl<G: Writes> Program for Paged<G> {
    type Model = Live<G::State>;
    type Msg = Msg<G>;
    type Effect = G::Effect;
    type Flags = G::Flags;
    type Slot = Slot<Ask<G>>;
    type Sub = Source<<Of<G> as Store>::Letter>;

    fn init(flags: G::Flags) -> (Self::Model, Vec<G::Effect>) {
        let mut live = Live::start(G::replica(&flags));
        let (acts, mut effects) = G::init(flags);
        for act in acts {
            effects.extend(Self::update(&mut live, Msg::Act(act)));
        }
        (live, effects)
    }

    fn update(live: &mut Self::Model, msg: Msg<G>) -> Vec<G::Effect> {
        let Ok(known) = live.known() else {
            return Vec::new();
        };
        match msg {
            Msg::Act(act) => {
                let (update, effects) = G::act(known, act);
                live.write(update, G::now);
                match live.known() {
                    Ok(_) => effects,
                    Err(_) => Vec::new(),
                }
            }
            Msg::Undo => {
                let at = G::now(known);
                live.step(live::Msg::Undo(at));
                Vec::new()
            }
            Msg::End(wait, end) => {
                live.step(live::Msg::End(wait, end));
                Vec::new()
            }
            Msg::Store(spoken) => {
                live.step(live::Msg::Heard(spoken));
                Vec::new()
            }
        }
    }

    fn view(live: &Self::Model) -> Node<Msg<G>> {
        match live.known() {
            Ok(known) => view! { Div "root" [
                G::view(known).map(Msg::Act),
                pinned(live.waits().map(|words| view! { P "offline" [words] })),
            ] },
            Err(words) => el(Tag::P).child(text(words.to_owned())).node(),
        }
    }

    fn unanswered(live: &Self::Model) -> BTreeSet<ObjectKey> {
        live.unanswered()
    }

    fn refused(live: &Self::Model) -> BTreeSet<ObjectKey> {
        live.refused()
    }

    fn subscriptions(live: &Self::Model) -> Subs<Self::Slot, Self::Sub> {
        live.sources().map(Slot::Live, |source| source)
    }
}

#[cfg(feature = "host")]
pub use hosted::{HostedPage, Input, Offer, Pressed, Reply};

/// A page a host drives over JSON. The store's source talks in inputs of its own, named by the handle of the
/// `Store` slot: `{"type": "Stored", "ask", "at", "whose"}` (the instant it was heard, in milliseconds since the
/// epoch, and `"Person"` when only the person writes to that store, else `"Outside"`) with the holder's answer as its
/// text, `{"type": "Unreached", "ask"}`, `{"type": "Refused", "ask", "words"}` (the holder, or what carries to it, took
/// nothing of the letter, and says why), `{"type": "Unkept", "ask", "why"}` (the device took nothing, and `why` is an
/// [`Unkept`](crate::gap::Unkept)) and `{"type": "Online", "ask"}`. A press on Undo is `{"type": "Undo", "ask"}`, with
/// the handle of the `Undo` slot or of a `Waits` slot, and the end of a wait's time is `{"type": "Waited", "ask"}`. A
/// page's own inputs must not use those seven names.
#[cfg(feature = "host")]
mod hosted {
    use prodrome_json::{At as Json, FromJson, Refused};
    use serde::Serialize;

    use super::{Ask, Asking, Msg, Paged, Slot, Writes};
    use crate::gap::Unkept;
    use crate::host::Hosted;
    use crate::live::{self, Heard, Refusal};
    use crate::program::Whose;
    use crate::replica::{End, Store};
    use crate::state::Shared;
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
                Self::Live(slot) => slot.kind(),
            }
        }
    }

    impl Kinded for live::Slot {
        fn kind(&self) -> &'static str {
            match self {
                Self::Store(_) => "Store",
                Self::Undo(_) => "Undo",
                Self::Waits(_) => "Waits",
            }
        }
    }

    #[derive(FromJson)]
    #[serde(tag = "type")]
    enum Said {
        Unreached { ask: Handle },
        Refused { ask: Handle, words: String },
        Unkept { ask: Handle, why: Unkept },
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
        Refused(Handle, Refusal),
        Online(Handle),
        Page(I),
    }

    #[derive(FromJson)]
    #[serde(tag = "type")]
    pub enum Offer {
        Undo { ask: Handle },
        Waited { ask: Handle },
    }

    /// What became of an offer to undo, or an input of the page's own.
    pub enum Pressed<I> {
        Offer(Offer),
        Page(I),
    }

    impl<I: FromJson> FromJson for Pressed<I> {
        fn read(at: Json<'_>) -> Result<Self, Refused> {
            at.read()
                .map(Self::Offer)
                .or_else(|_| at.read().map(Self::Page))
        }
    }

    impl<I: Frontier> Frontier for Pressed<I> {
        fn at(&self) -> ReadAt {
            match self {
                Self::Offer(_) => ReadAt::Unsaid,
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
                    Said::Refused { ask, words } => Self::Refused(ask, Refusal::Words(words)),
                    Said::Unkept { ask, why } => Self::Refused(ask, Refusal::Unkept(why)),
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
        pub fn heard<X>(self) -> Result<(Handle, Heard<X, Refusal>), I> {
            match self {
                Self::Unreached(handle) => Ok((handle, Heard::Unreached)),
                Self::Refused(handle, why) => Ok((handle, Heard::Refused(why))),
                Self::Online(handle) => Ok((handle, Heard::Online)),
                Self::Page(input) => Err(input),
            }
        }
    }

    impl<R> Reply<R> {
        /// The handle of the store's slot, which its answer came through, and when it was heard, or the page's own reply.
        pub fn stored(self) -> Result<(Handle, i64), R> {
            match self {
                Self::Store(handle, at, _) => Ok((handle, at)),
                Self::Page(reply) => Err(reply),
            }
        }
    }

    /// The runtime's own slot that a handle names; none for the page's asks.
    fn live<A>(slot: Option<Slot<A>>) -> Option<live::Slot> {
        match slot {
            Some(Slot::Live(slot)) => Some(slot),
            Some(Slot::Asked(_)) | None => None,
        }
    }

    /// The page's own ask a handle names; none for the runtime's own slots.
    fn page<A>(slot: Option<Slot<A>>) -> Option<A> {
        match slot {
            Some(Slot::Asked(ask)) => Some(ask),
            Some(Slot::Live(_)) | None => None,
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
                Ok((handle, heard)) => live(ask(handle))?.hears(heard).map(Msg::Store),
                Err(Pressed::Offer(Offer::Undo { ask: handle })) => match live(ask(handle))? {
                    live::Slot::Undo(_) => Some(Msg::Undo),
                    live::Slot::Waits(wait) => Some(Msg::End(wait, End::Back)),
                    live::Slot::Store(_) => None,
                },
                Err(Pressed::Offer(Offer::Waited { ask: handle })) => match live(ask(handle))? {
                    live::Slot::Waits(wait) => Some(Msg::End(wait, End::Out)),
                    live::Slot::Undo(_) | live::Slot::Store(_) => None,
                },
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
                Ok((handle, _)) => live(ask(handle))?.hears(Heard::read(&text)).map(Msg::Store),
                Err(reply) => G::reply(reply, text, |handle| page(ask(handle))).map(Msg::Act),
            }
        }
    }
}
