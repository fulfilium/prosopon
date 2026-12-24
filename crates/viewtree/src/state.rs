//! A page's state as a product of parts, each with a place, and an update as the events that change it.
//!
//! A [`Part`] is a value and the events that change it. A page's state is a struct with one field per part
//! (`#[derive(Parts)]`), and an [`Update`] is the ordered events a person's act makes, so `then` is
//! concatenation and the empty update is the identity. What is read of a shared part carries a [`Gap`] for each of
//! the person's own writes the store of record has not yet taken, and the heads its value stands at.

use std::collections::BTreeMap;
use std::fmt::Debug;
use std::marker::PhantomData;

use crate::replica::{Reach, Store};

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
    /// Concurrent events are both kept, and a reading says so (the store's own register).
    MultiValue,
}

/// A value and the events that change it.
pub trait Part {
    type Value: Clone + Default + PartialEq + Debug;
    type Event: Clone + PartialEq + Debug;
    /// What an event is about: the row it changes, which a gap is drawn on.
    type Key: Clone + Ord + Debug;
    const WRITERS: Writers;
    fn apply(value: &mut Self::Value, event: &Self::Event);
    fn key(event: &Self::Event) -> Self::Key;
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
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ObjectKey(pub String);

/// Where one of the person's own writes stands, while the store of record's last word does not include it.
/// A write that has settled has no entry, and no case here.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Gap {
    /// Sent, and the store is reachable.
    Going,
    /// Kept on this device, and the store is not reachable.
    KeptHere,
    /// The store refused it, in these words.
    Refused { words: String },
}

/// One of the person's own writes the store of record has not taken: the row it is about, when it was written (in
/// milliseconds on the page's clock), and where it stands.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Unsettled<K> {
    pub row: K,
    pub at: u64,
    pub gap: Gap,
}

/// What a page reads of a part. Loading is `at == None`, and settled is "not a key of `gap`": no page stores either.
pub struct KnownPart<P: Part> {
    /// The value at `at`, with `apply` of each own write `at` does not cover.
    pub value: P::Value,
    /// The heads the value was computed at; `None` while no answer has come, and for a view or device part.
    pub at: Option<BTreeMap<String, Vec<String>>>,
    /// The person's own writes the store of record's frontier does not cover, or that it refused.
    pub gap: BTreeMap<ObjectKey, Unsettled<P::Key>>,
}

// By hand: a derive would ask the marker type `P` itself to be `Clone`, `Debug` and `PartialEq`.
impl<P: Part> Clone for KnownPart<P> {
    fn clone(&self) -> Self {
        Self {
            value: self.value.clone(),
            at: self.at.clone(),
            gap: self.gap.clone(),
        }
    }
}

impl<P: Part> Debug for KnownPart<P> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("KnownPart")
            .field("value", &self.value)
            .field("at", &self.at)
            .field("gap", &self.gap)
            .finish()
    }
}

impl<P: Part> PartialEq for KnownPart<P> {
    fn eq(&self, other: &Self) -> bool {
        self.value == other.value && self.at == other.at && self.gap == other.gap
    }
}

impl<P: Part> KnownPart<P> {
    /// What a row shows of its writes that have not settled: where the latest of them stands, so a refused write
    /// that the person has tried again no longer speaks.
    #[must_use]
    pub fn gap_of(&self, row: &P::Key) -> Option<&Unsettled<P::Key>> {
        self.gap
            .values()
            .filter(|u| &u.row == row)
            .max_by_key(|u| u.at)
    }

    /// Whether any write is kept on this device for want of the store.
    #[must_use]
    pub fn kept_here(&self) -> bool {
        self.gap.values().any(|u| u.gap == Gap::KeptHere)
    }
}

impl<P: Part> Default for KnownPart<P> {
    fn default() -> Self {
        Self {
            value: P::Value::default(),
            at: None,
            gap: BTreeMap::new(),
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
    /// Reads every shared part again from the replica.
    ///
    /// # Errors
    /// What the store holds has no honest reading.
    fn read(replica: &Self::Replica, known: &mut Self::Known, reach: Reach) -> Result<(), String>;
    /// Takes in what the store sent: into the store, then into each part the server computes.
    ///
    /// # Errors
    /// The answer is not one the replica can take; it may have taken part of it.
    fn join(
        replica: &mut Self::Replica,
        answer: &<Self::Store as Store>::Answer,
    ) -> Result<(), String>;
    /// The readings to ask the server for.
    ///
    /// # Errors
    /// What the store holds has no honest reading.
    fn readings(replica: &Self::Replica) -> Result<Vec<String>, String>;
    /// Whether any shared part holds a write kept on this device for want of the store.
    fn kept_here(known: &Self::Known) -> bool;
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
pub struct Update<S: Parts>(pub(crate) Vec<Change<S::Event, S::Write>>);

/// One change: an event, or writes that can be undone together.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Change<E, W> {
    Event(E),
    Undoable(Undoable<W>),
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
                .map(|event| Change::Event(F::put(event)))
                .collect(),
        )
    }
}

impl<S: Shared> Update<S> {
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
        Self(vec![Change::Undoable(Undoable {
            words: words.into(),
            writes,
            same_row: |one, other| F::P::key(one) == F::P::key(other),
        })])
    }
}
