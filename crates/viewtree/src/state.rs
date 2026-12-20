//! A page's state as a product of parts, each with a place, and an update as the events that change it.
//!
//! A [`Part`] is a value and the events that change it. A page's state is a struct with one field per part
//! (`#[derive(Parts)]`), and an [`Update`] is the ordered events a person's act makes, so `then` is
//! concatenation and the empty update is the identity. What is read of a shared part carries a [`Gap`] for each of
//! the person's own writes the store of record has not yet taken.

use std::collections::BTreeMap;
use std::fmt::Debug;
use std::marker::PhantomData;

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
    const WRITERS: Writers;
    fn apply(value: &mut Self::Value, event: &Self::Event);
}

/// A part that holds what it was last set to.
pub struct Set<T>(PhantomData<fn() -> T>);

impl<T: Clone + Default + PartialEq + Debug> Part for Set<T> {
    type Value = T;
    type Event = T;
    const WRITERS: Writers = Writers::One;
    fn apply(value: &mut T, event: &T) {
        value.clone_from(event);
    }
}

/// The name of one of the person's own writes: the store's name for the object.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ObjectKey(pub String);

/// Where one of the person's own writes stands, while the store of record's last word does not include it.
/// A write that has settled has no entry, and no case here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Gap {
    /// Sent, and the store is reachable; `since` is when it was written, in milliseconds.
    Going { since: u64 },
    /// Kept on this device, and the store is not reachable.
    KeptHere,
    /// The store refused it, in these words.
    Refused { words: String },
}

/// What a page reads of a part: its value, and the gap of each of the person's own writes to it.
#[derive(Debug, Clone, PartialEq)]
pub struct KnownPart<P: Part> {
    pub value: P::Value,
    pub gap: BTreeMap<ObjectKey, Gap>,
}

impl<P: Part> Default for KnownPart<P> {
    fn default() -> Self {
        Self {
            value: P::Value::default(),
            gap: BTreeMap::new(),
        }
    }
}

/// A struct with one field per part, which `#[derive(Parts)]` writes.
pub trait Parts: Sized {
    /// The same fields, each as what the page reads of its part.
    type Known: Clone + Default + Debug + PartialEq;
    /// One event of one field.
    type Event: Clone + Debug + PartialEq;
    /// The one shared part.
    type Shared: Part;
    fn place(event: &Self::Event) -> Place;
    fn apply(known: &mut Self::Known, event: &Self::Event);
    fn shared(known: &mut Self::Known) -> &mut KnownPart<Self::Shared>;
}

pub type Known<S> = <S as Parts>::Known;

/// A field of a struct of parts: where its events go in the state's, and where its reading is.
pub trait Field<S: Parts> {
    type P: Part;
    fn get(known: &S::Known) -> &KnownPart<Self::P>;
    fn put(event: <Self::P as Part>::Event) -> S::Event;
}

/// The events a person's act makes, in order.
#[derive(Debug, Clone, PartialEq)]
pub struct Update<S: Parts>(pub Vec<S::Event>);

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
        Self(events.into_iter().map(F::put).collect())
    }

    /// What the update does to what is read.
    pub fn run(&self, known: &mut S::Known) {
        for event in &self.0 {
            S::apply(known, event);
        }
    }

    /// The events the store of record is written.
    #[must_use]
    pub fn shared(&self) -> Vec<&S::Event> {
        self.0
            .iter()
            .filter(|e| matches!(S::place(e), Place::Shared(_)))
            .collect()
    }
}
