//! A page's state as a product of parts, each with a place, and an update as the events that change it.
//!
//! A [`Part`] is a value and the events that change it. A page's state is a struct with one field per part
//! (`#[derive(Parts)]`), and an [`Update`] is the ordered events a person's act makes, so `then` is
//! concatenation and the empty update is the identity. What is read of a shared part carries the [`Standing`] of each
//! of the person's own writes, and the heads its value stands at.

use std::collections::BTreeMap;
use std::fmt::Debug;
use std::marker::PhantomData;

use crate::gap::Mark;
use crate::replica::{Heads, Joined, Needs, Network, Over, Store, Writes};

/// Where a part lives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// Lost when the page closes.
    View,
    /// Kept on this device, and read by no other.
    Device,
    /// Written to the store of that name, and read by whoever reads it.
    Shared(&'static str),
}

/// What two writers of a part at once do to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Writers {
    /// One writer, so the part is never shared.
    One,
    /// Any two events give the same value in either order.
    Commute,
    /// Concurrent events about one thing are both kept, and a reading says so (the store's own register). Events about
    /// two things give the same value in either order.
    MultiValue,
}

/// A value and the events that change it.
pub trait Part {
    type Value: Clone + Default + PartialEq + Debug;
    type Event: Clone + PartialEq + Debug;
    /// What an event is about: the row it changes, on which the standing of a write is drawn.
    type Key: Clone + Ord + Debug;
    const WRITERS: Writers;
    fn apply(value: &mut Self::Value, event: &Self::Event);
    fn key(event: &Self::Event) -> Self::Key;
    /// Whether `value` shows the thing `key`, so that a person who reads it can write about that thing. A tab that reads
    /// the value from a server then holds what was written about the thing, and a write rests on it.
    ///
    /// Law: an event about one thing changes what is shown of no other. For `key` other than `Self::key(event)`,
    /// `shows` after `apply(value, event)` is `shows` before it.
    #[must_use]
    fn shows(_value: &Self::Value, _key: &Self::Key) -> bool {
        true
    }
}

/// A part that holds what it was last set to.
pub struct Set<T>(PhantomData<fn() -> T>);

impl<T: Clone + Default + PartialEq + Debug> Part for Set<T> {
    type Value = T;
    type Event = T;
    type Key = ();
    const WRITERS: Writers = Writers::One;
    fn apply(value: &mut T, event: &T) {
        value.clone_from(event);
    }
    fn key(_: &T) {}
}

/// The name of one of the person's own writes: the store's name for the object.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ObjectKey(pub String);

/// A place that takes part in a store. Each has a set of its events, and that set only grows.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "host", derive(serde::Serialize, ts_rs::TS))]
pub enum Holder {
    /// What this device keeps when the page is closed.
    Device,
    /// Another program, by the name that the store gives it: a server that judges, or another person's program.
    Other(String),
}

/// What one holder has said of one write. The order is that of the variants: what a holder says only goes up, and two
/// answers together say the greater. A refusal is for ever, so a person who tries again makes another write.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Said {
    /// Nothing, because it is told of the write only when a [`Wait`] is over, of this write or of one that it rests on.
    Waits,
    NotYet,
    Has,
    Refused {
        words: String,
    },
}

/// What the device has said of one write. It judges none: a device with no room for now says so of itself, and may keep
/// the write later.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kept {
    NotYet,
    Has,
}

/// Where a write stands: what each holder of its store has said of it. Everything a page says of a write is a reading
/// of this function.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Standing {
    pub device: Kept,
    /// Every other holder that the store has, by its name.
    pub others: BTreeMap<String, Said>,
}

impl Standing {
    /// The device has it.
    #[must_use]
    pub fn kept(&self) -> bool {
        self.device == Kept::Has
    }

    /// Another holder is not told of it yet, on purpose.
    #[must_use]
    pub fn waits(&self) -> bool {
        self.others.values().any(|said| *said == Said::Waits)
    }

    /// Some holder has it, so nothing is lost when the page is closed.
    #[must_use]
    pub fn saved(&self) -> bool {
        self.kept() || self.others.values().any(|said| *said == Said::Has)
    }

    /// Every other holder has it. It is true of every write where the store has no other holder.
    #[must_use]
    pub fn arrived(&self) -> bool {
        self.others.values().all(|said| *said == Said::Has)
    }

    /// The words of another holder that refused it.
    #[must_use]
    pub fn refused(&self) -> Option<&str> {
        self.others.values().find_map(|said| match said {
            Said::Refused { words } => Some(words.as_str()),
            Said::Waits | Said::NotYet | Said::Has => None,
        })
    }

    /// Nothing more is waited for: some holder has it and so has every other one, or one refused it.
    #[must_use]
    pub fn settled(&self) -> bool {
        self.refused().is_some() || self.saved() && self.arrived()
    }
}

/// One of the person's own writes: when it was made, in milliseconds on the page's clock, where it stands, and the wait
/// that it is in.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Written {
    pub at: u64,
    pub standing: Standing,
    /// Its wait, while the person can still end that. `Msg::End(wait, End::Back)` takes back every write of the wait.
    pub wait: Option<ObjectKey>,
}

/// What a page reads of a part. Loading is `at == None`: no page stores it.
pub struct KnownPart<P: Part> {
    /// The value at `at`, with `apply` of each own write `at` does not cover.
    pub value: P::Value,
    /// The heads the value was computed at; `None` while no answer has come, and for a view or device part.
    pub at: Option<BTreeMap<String, Vec<String>>>,
    /// The person's own writes by the row they are about, each row's in the order they were made in.
    pub own: BTreeMap<P::Key, Vec<(ObjectKey, Written)>>,
    /// Whether every holder but the device can be reached; `Online` for a view or device part.
    pub network: Network,
}

// By hand: a derive would ask the marker type `P` itself to be `Clone`, `Debug` and `PartialEq`.
impl<P: Part> Clone for KnownPart<P> {
    fn clone(&self) -> Self {
        Self {
            value: self.value.clone(),
            at: self.at.clone(),
            own: self.own.clone(),
            network: self.network,
        }
    }
}

impl<P: Part> Debug for KnownPart<P> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("KnownPart")
            .field("value", &self.value)
            .field("at", &self.at)
            .field("own", &self.own)
            .field("network", &self.network)
            .finish()
    }
}

impl<P: Part> PartialEq for KnownPart<P> {
    fn eq(&self, other: &Self) -> bool {
        self.value == other.value
            && self.at == other.at
            && self.own == other.own
            && self.network == other.network
    }
}

impl<P: Part> KnownPart<P> {
    /// What a row says at `now` of its writes: where the latest that has not settled stands. A refused write that the
    /// person has tried again no longer speaks.
    #[must_use]
    pub fn mark(&self, row: &P::Key, now: u64) -> Mark<'_> {
        let mut later = false;
        let mut own = self.own.get(row).into_iter().flatten().rev();
        let speaks = own.find(|(_, write)| {
            let refused = write.standing.refused().is_some();
            let settled = !refused && write.standing.settled();
            let speaks = !(settled || refused && later);
            later |= settled;
            speaks
        });
        Mark::of(speaks.map(|(_, write)| write), self.network, now)
    }

    /// Where the person's latest write about `row` stands, or nothing when they made none.
    #[must_use]
    pub fn standing(&self, row: &P::Key) -> Option<&Standing> {
        let (_, latest) = self.own.get(row)?.last()?;
        Some(&latest.standing)
    }
}

impl<P: Part> Default for KnownPart<P> {
    fn default() -> Self {
        Self {
            value: P::Value::default(),
            at: None,
            own: BTreeMap::new(),
            network: Network::Online,
        }
    }
}

/// A struct with one field per part, which `#[derive(Parts)]` writes. A struct none of whose parts is shared names no
/// store; [`Shared`] is what the derive adds when one is.
pub trait Parts: Sized {
    /// The same fields, each as what the page reads of its part.
    type Known: Clone + Default + Debug + PartialEq;
    /// One event of one field.
    type Event: Clone + Debug + PartialEq;
    /// A write to the store the shared parts share; no value when no part is shared.
    type Write: Clone + Debug + PartialEq;
    fn place(event: &Self::Event) -> Place;
    /// Applies the event of a view or device part.
    fn apply(known: &mut Self::Known, event: &Self::Event);
}

/// A struct of parts some of which are shared: the store they are written to, and who computes each.
pub trait Shared: Parts {
    /// The store the shared parts are written to.
    type Store: Store<Event = Self::Write>;
    /// The store, and who computes each shared part.
    type Replica: Clone;
    /// The event, when it is a shared part's: a write to the store.
    fn shared_event(event: &Self::Event) -> Option<&Self::Write>;
    fn store(replica: &Self::Replica) -> &Self::Store;
    fn store_mut(replica: &mut Self::Replica) -> &mut Self::Store;
    /// Reads every shared part again from the replica, whose own writes are `writes`. It gives the heads that all of them
    /// together stand at, which is what the person sees: a page is seen as a whole, and not part by part.
    ///
    /// # Errors
    /// What the store holds has no honest reading.
    fn read(
        replica: &Self::Replica,
        writes: &Writes<Self::Write>,
        known: &mut Self::Known,
        network: Network,
    ) -> Result<Heads, String>;
    /// Takes in what a holder said: into the store, then into each part the server computes. It gives what the store says
    /// of the answer.
    ///
    /// # Errors
    /// The answer is not one the replica can take, and the replica is as it was; or what the store now holds has no
    /// honest reading.
    fn join(
        replica: &mut Self::Replica,
        from: &Holder,
        answer: &<Self::Store as Store>::Answer,
    ) -> Result<Joined, String>;
    /// What to ask a holder for.
    fn needs(replica: &Self::Replica) -> Needs;
}

pub type Known<S> = <S as Parts>::Known;

/// A field of a struct of parts: where its events go in the state's, and where its reading is.
pub trait Field<S: Parts> {
    type P: Part;
    fn get(known: &S::Known) -> &KnownPart<Self::P>;
    fn put(event: <Self::P as Part>::Event) -> S::Event;
}

/// A field whose part is shared, so its events are writes to the store. The derive says which fields are.
pub trait SharedField<S: Shared>: Field<S, P: Part<Event = S::Write>> {}

/// What a person's act changes, in order.
pub struct Update<S: Parts>(pub(crate) Changes<S>);

/// The changes of an update in their order, each with the history that it is written over.
pub(crate) type Changes<S> = Vec<(Seen, Change<<S as Parts>::Event, <S as Parts>::Write>)>;

/// The history that a change is made over, if it writes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Seen {
    Screen,
    Named(Heads),
}

impl Seen {
    /// What a store is asked to write over, where what the page shows stands at `screen`.
    pub(crate) fn over<'a>(&'a self, screen: &'a Heads) -> Over<'a> {
        match self {
            Seen::Screen => Over::Screen(screen),
            Seen::Named(heads) => Over::Named(heads),
        }
    }
}

/// One change: an event, or writes that can be undone together.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Change<E, W> {
    Event(E),
    Undoable(Undoable<W>),
    Held(Wait, Vec<W>),
}

/// How long writes wait on the device before any other holder hears of them, and what a notice says beside the Undo that
/// takes them back.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "host", derive(serde::Serialize, ts_rs::TS))]
#[cfg_attr(feature = "host", serde(tag = "type", rename = "Waits"))]
pub struct Wait {
    pub words: String,
    /// In milliseconds, of a page that is in view.
    pub ms: u32,
}

/// Writes of one part, each with its inverse, and the words that say what they did.
#[derive(Debug, Clone)]
pub(crate) struct Undoable<W> {
    pub(crate) words: String,
    pub(crate) writes: Vec<(W, W)>,
    /// Whether two writes are about one row, as the part's [`Part::key`] says.
    same_row: fn(&W, &W) -> bool,
}

// By hand: `same_row` is the part's, and a function has no equality.
impl<W: PartialEq> PartialEq for Undoable<W> {
    fn eq(&self, other: &Self) -> bool {
        self.words == other.words && self.writes == other.writes
    }
}

impl<W> Undoable<W> {
    /// Whether `write` is about a row that these writes changed.
    pub(crate) fn touched_by(&self, write: &W) -> bool {
        self.writes
            .iter()
            .any(|(done, _)| (self.same_row)(done, write))
    }
}

// By hand, as for `KnownPart`: the struct of parts itself is never a value.
impl<S: Parts> Clone for Update<S> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<S: Parts> Debug for Update<S> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Update").field(&self.0).finish()
    }
}

impl<S: Parts> PartialEq for Update<S> {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl<S: Parts> Default for Update<S> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<S: Parts> Update<S> {
    #[must_use]
    pub fn none() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn then(mut self, next: Update<S>) -> Self {
        self.0.extend(next.0);
        self
    }

    /// The events of one field's part, as the state's.
    #[must_use]
    pub fn over<F: Field<S>>(events: impl IntoIterator<Item = <F::P as Part>::Event>) -> Self {
        Self(
            events
                .into_iter()
                .map(|event| (Seen::Screen, Change::Event(F::put(event))))
                .collect(),
        )
    }
}

impl<S: Shared> Update<S> {
    /// Writes that have no inverse, such as one that a server pays by. They take effect here at once, and no holder but
    /// the device hears of them for `ms` milliseconds. Until then a notice says `words` beside an Undo that takes them
    /// back: then they were never written.
    ///
    /// The wait ends early when the page is put away, because a page that nobody looks at may never run again. One that
    /// was cut short begins again when the page next opens.
    #[must_use]
    pub fn held(
        words: impl Into<String>,
        ms: u32,
        writes: impl IntoIterator<Item = S::Write>,
    ) -> Self {
        let writes: Vec<_> = writes.into_iter().collect();
        if writes.is_empty() {
            return Self::none();
        }
        let words = words.into();
        Self(vec![(
            Seen::Screen,
            Change::Held(Wait { words, ms }, writes),
        )])
    }

    /// These changes, each written over the history that `heads` name and the person's own writes, and not over what the
    /// screen shows: a row that was drawn elsewhere is answered over what it was drawn from. Where two calls nest, the
    /// outer one says.
    ///
    /// A store that does not hold one of the heads writes nothing, and the page fails as for any write that it cannot
    /// make. So name the last writes about what the row shows, which a page that shows the row holds, also where it
    /// holds a part of the store. A local event is made over no history, and is as before. What an Undo writes is made
    /// over the screen, because the person sees the screen when they press it.
    #[must_use]
    pub fn made_over(mut self, heads: &Heads) -> Self {
        for (seen, _) in &mut self.0 {
            *seen = Seen::Named(heads.clone());
        }
        self
    }

    /// Writes that the page offers to undo, each with its inverse: a notice says `words` beside an Undo that writes the
    /// inverses, and it goes when the store refuses one of the writes or the page writes one of their rows again.
    ///
    /// The page owes that an inverse is about its write's row and that the write and then the inverse read as before.
    #[must_use]
    pub fn undoable<F: SharedField<S>>(
        words: impl Into<String>,
        writes: impl IntoIterator<Item = (S::Write, S::Write)>,
    ) -> Self {
        let writes: Vec<_> = writes.into_iter().collect();
        if writes.is_empty() {
            return Self::none();
        }
        let undoable = Undoable {
            words: words.into(),
            writes,
            same_row: |one, other| F::P::key(one) == F::P::key(other),
        };
        Self(vec![(Seen::Screen, Change::Undoable(undoable))])
    }
}
