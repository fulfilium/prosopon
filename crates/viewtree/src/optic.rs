//! One family of ways into a part of a larger value, and `over`, the one operation that draws a part through any of
//! them.
//!
//! A lens has one key, a prism has none or one, and a traversal has one per entry, so all three are an [`Optic`]:
//! the keys where a focus stands, the focus at a key, and what the person's own writes say of that key. A
//! [`Field`](crate::state::Field) is the lens ([`Via`]), [`Each`] is the traversal of a keyed part, and [`Then`]
//! composes any two. The mark of a key is read here and nowhere else, so the leaf a part draws never sees a gap.

use std::collections::BTreeMap;
use std::fmt::Debug;
use std::hash::{Hash, Hasher};
use std::marker::PhantomData;
use std::rc::Rc;

use crate::gap::{Held, Mark};
use crate::node::{Node, lazy};
use crate::state::{Field, KnownPart, Part, Parts};

/// Where in an `A` there are foci, and what is known of each.
#[diagnostic::on_unimplemented(
    message = "`{Self}` is not an optic",
    label = "`over` and `list` take the way into a part, not the part's value",
    note = "a field of the page's state is `Via::<State, StateField>::new()`: the `Parts` derive names the marker after the struct and the field",
    note = "a keyed part's entries are `Each::<Part>::new()`, a sum's case is a type that implements `Prism`, and `Then(outer, inner)` joins two"
)]
pub trait Optic<A> {
    /// Names a place: `()` for one that is the only one, the entry's key for a keyed collection.
    type Key: Clone + Ord + Debug;
    type Focus: 'static;
    /// The places that have a focus, in order.
    fn keys(&self, a: &A) -> Vec<Self::Key>;
    fn at<'a>(&self, a: &'a A, key: &Self::Key) -> Option<&'a Self::Focus>;
    /// What the latest unsettled write of the person's own at `key` says. Nothing, unless the focus is a reading.
    fn mark<'a>(&self, _a: &'a A, _key: &Self::Key, _now: u64) -> Mark<'a> {
        Mark::Quiet
    }
}

/// An optic whose foci can be written in place.
pub trait Put<A>: Optic<A> {
    fn at_mut<'a>(&self, a: &'a mut A, key: &Self::Key) -> Option<&'a mut Self::Focus>;
}

/// An optic with at most one focus, which a focus can build the whole from.
#[diagnostic::on_unimplemented(
    message = "`{Self}` is not a prism",
    label = "a choice needs a way into one case of a sum that can also build the sum from that case",
    note = "hold the open-or-closed state as an enum case (`enum Open {{ Shut, Adding(Draft) }}`), not a flag beside an option",
    note = "implement `Optic<Open, Key = ()>` for the case, and `Prism<Open>` with `review` building `Open::Adding(draft)`"
)]
pub trait Prism<A>: Optic<A, Key = ()> {
    fn review(&self, focus: Self::Focus) -> A;
}

/// A field of a struct of parts, as an optic of the struct's reading: one key, and the part's reading as the focus.
pub struct Via<S, F>(PhantomData<fn() -> (S, F)>);

impl<S, F> Clone for Via<S, F> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<S, F> Copy for Via<S, F> {}

impl<S, F> Via<S, F> {
    #[must_use]
    pub const fn new() -> Self {
        Self(PhantomData)
    }
}

impl<S, F> Default for Via<S, F> {
    fn default() -> Self {
        Self::new()
    }
}

impl<S: Parts, F: Field<S>> Optic<S::Known> for Via<S, F>
where
    F::P: 'static,
{
    type Key = ();
    type Focus = KnownPart<F::P>;
    fn keys(&self, _: &S::Known) -> Vec<()> {
        vec![()]
    }
    fn at<'a>(&self, a: &'a S::Known, (): &()) -> Option<&'a KnownPart<F::P>> {
        Some(F::get(a))
    }
}

/// The entries of a keyed part's value, one focus each, with the mark of the part's own writes about that key.
pub struct Each<P>(PhantomData<fn() -> P>);

impl<P> Clone for Each<P> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<P> Copy for Each<P> {}

impl<P> Each<P> {
    #[must_use]
    pub const fn new() -> Self {
        Self(PhantomData)
    }
}

impl<P> Default for Each<P> {
    fn default() -> Self {
        Self::new()
    }
}

/// A value made of entries, each found by a key, in the value's own order. A map's order is its keys' order; a
/// sequence the person reorders lists its entries in the order they stand in.
#[diagnostic::on_unimplemented(
    message = "`{Self}` has no key for its entries",
    label = "`Each` draws a row by its key, and an index moves when a row above it goes",
    note = "hold the rows in a `BTreeMap<Id, Row>`, or implement `Entries` with the row's own id as `Key`"
)]
pub trait Entries {
    type Key: Clone + Ord + Debug;
    type Item: 'static;
    fn keys(&self) -> Vec<Self::Key>;
    fn get(&self, key: &Self::Key) -> Option<&Self::Item>;
}

impl<K: Clone + Ord + Debug, V: 'static> Entries for BTreeMap<K, V> {
    type Key = K;
    type Item = V;
    fn keys(&self) -> Vec<K> {
        BTreeMap::keys(self).cloned().collect()
    }
    fn get(&self, key: &K) -> Option<&V> {
        BTreeMap::get(self, key)
    }
}

impl<P> Optic<KnownPart<P>> for Each<P>
where
    P: Part + 'static,
    P::Value: Entries<Key = P::Key>,
{
    type Key = P::Key;
    type Focus = <P::Value as Entries>::Item;
    fn keys(&self, a: &KnownPart<P>) -> Vec<P::Key> {
        a.value.keys()
    }
    fn at<'a>(&self, a: &'a KnownPart<P>, key: &P::Key) -> Option<&'a Self::Focus> {
        a.value.get(key)
    }
    fn mark<'a>(&self, a: &'a KnownPart<P>, key: &P::Key, now: u64) -> Mark<'a> {
        Mark::of(a.gap_of(key), now)
    }
}

/// The entries of a plain value, as foci with no writes of their own to mark. It lets a value held inside another
/// focus, such as a map of maps, be walked by [`Then`] like any other.
pub struct All<E>(PhantomData<fn() -> E>);

impl<E> Clone for All<E> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<E> Copy for All<E> {}

impl<E> All<E> {
    #[must_use]
    pub const fn new() -> Self {
        Self(PhantomData)
    }
}

impl<E> Default for All<E> {
    fn default() -> Self {
        Self::new()
    }
}

impl<E: Entries> Optic<E> for All<E> {
    type Key = E::Key;
    type Focus = E::Item;
    fn keys(&self, a: &E) -> Vec<E::Key> {
        a.keys()
    }
    fn at<'a>(&self, a: &'a E, key: &E::Key) -> Option<&'a E::Item> {
        a.get(key)
    }
}

/// `O`, then `P` inside each of its foci. A key is the two keys, and the mark is the inner one's: a part sees its own
/// field's writes and no other's.
#[derive(Clone, Copy)]
pub struct Then<O, P>(pub O, pub P);

impl<A, O: Optic<A>, P: Optic<O::Focus>> Optic<A> for Then<O, P> {
    type Key = (O::Key, P::Key);
    type Focus = P::Focus;
    fn keys(&self, a: &A) -> Vec<Self::Key> {
        self.0
            .keys(a)
            .into_iter()
            .flat_map(|outer| {
                let inner = self
                    .0
                    .at(a, &outer)
                    .map(|f| self.1.keys(f))
                    .unwrap_or_default();
                inner.into_iter().map(move |i| (outer.clone(), i))
            })
            .collect()
    }
    fn at<'a>(&self, a: &'a A, (outer, inner): &Self::Key) -> Option<&'a P::Focus> {
        self.1.at(self.0.at(a, outer)?, inner)
    }
    fn mark<'a>(&self, a: &'a A, (outer, inner): &Self::Key, now: u64) -> Mark<'a> {
        self.0
            .at(a, outer)
            .map_or(Mark::Quiet, |f| self.1.mark(f, inner, now))
    }
}

impl<A, O: Put<A>, P: Put<O::Focus>> Put<A> for Then<O, P> {
    fn at_mut<'a>(&self, a: &'a mut A, (outer, inner): &Self::Key) -> Option<&'a mut P::Focus> {
        self.1.at_mut(self.0.at_mut(a, outer)?, inner)
    }
}

/// The foci of the first optic that the predicate keeps, each at its own key and under its own mark, in the first
/// optic's order: a list that a search or a filter narrows.
#[derive(Clone, Copy)]
pub struct Only<O, F>(pub O, pub F);

impl<A, O, F> Optic<A> for Only<O, F>
where
    O: Optic<A>,
    F: Fn(&O::Key, &O::Focus) -> bool,
{
    type Key = O::Key;
    type Focus = O::Focus;
    fn keys(&self, a: &A) -> Vec<O::Key> {
        let mut keys = self.0.keys(a);
        keys.retain(|key| self.at(a, key).is_some());
        keys
    }
    fn at<'a>(&self, a: &'a A, key: &O::Key) -> Option<&'a O::Focus> {
        self.0.at(a, key).filter(|focus| (self.1)(key, focus))
    }
    fn mark<'a>(&self, a: &'a A, key: &O::Key, now: u64) -> Mark<'a> {
        self.0.mark(a, key, now)
    }
}

/// Draws a focus at its key, under its mark, with whatever else the row reads.
pub type Draw<K, F, W, C> = for<'a> fn(&'a K, &'a F, Mark<'a>, &'a W) -> Node<C>;

/// A focus at its key, under its mark.
type Seat<K, F> = Rc<(K, F, Held)>;

/// Everything one row's drawing depends on.
type Row<K, F, W, C, M> = (Draw<K, F, W, C>, fn(&K, C) -> M, Seat<K, F>, W);

/// The rows of a list before any of them is drawn, in order: a value, so a list of these rows can be a [`lazy`] part.
pub struct Rows<K, F, W, C, M> {
    part: Draw<K, F, W, C>,
    name: fn(&K) -> String,
    lift: fn(&K, C) -> M,
    with: W,
    seats: Vec<Seat<K, F>>,
}

impl<K: Hash, F: Hash, W: Hash, C, M> Hash for Rows<K, F, W, C, M> {
    fn hash<H: Hasher>(&self, h: &mut H) {
        (self.part, self.name, self.lift, &self.with, &self.seats).hash(h);
    }
}

impl<K, F, W, C, M> Rows<K, F, W, C, M>
where
    K: Clone + Hash + 'static,
    F: Hash + 'static,
    W: Clone + Hash + 'static,
    C: 'static,
    M: 'static,
{
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.seats.is_empty()
    }

    /// The rows of each group, in their order here.
    pub fn grouped<G: Ord>(self, group_of: impl Fn(&K, &F) -> G) -> BTreeMap<G, Self> {
        let mut groups = BTreeMap::new();
        for seat in self.seats {
            let rows = groups
                .entry(group_of(&seat.0, &seat.1))
                .or_insert_with(|| Self {
                    part: self.part,
                    name: self.name,
                    lift: self.lift,
                    with: self.with.clone(),
                    seats: Vec::new(),
                });
            rows.seats.push(seat);
        }
        groups
    }

    /// Each row under its name, a [`lazy`] part: drawn again only when its key, its focus, its mark or `with` changed.
    #[must_use]
    pub fn draw(&self) -> Vec<(String, Node<M>)> {
        let row = |seat: &Seat<K, F>| {
            let row = (self.part, self.lift, Rc::clone(seat), self.with.clone());
            ((self.name)(&seat.0), lazy(draw_row, row))
        };
        self.seats.iter().map(row).collect()
    }
}

fn draw_row<K, F, W, C, M>((part, lift, seat, with): &Row<K, F, W, C, M>) -> Node<M>
where
    K: Clone + 'static,
    C: 'static,
    M: 'static,
{
    let (key, focus, held) = &**seat;
    let (lift, at) = (*lift, key.clone());
    part(key, focus, held.mark(), with).map(move |c| lift(&at, c))
}

/// Every key of `optic` that has a focus in `a`, in the optic's order, each to be drawn by `part` under its own mark,
/// named by `name`, its acts lifted by `lift`. The drawing of a key does not depend on any other key's focus or mark,
/// and a key keeps its name, so a keyed list of these rows stays still when other keys come and go.
///
/// `part`, `name` and `lift` are plain `fn`s, so a row can read nothing but its focus, its mark and `with`, which is
/// `&()` for nothing.
pub fn over<A, O, W, C, M>(
    optic: &O,
    a: &A,
    now: u64,
    with: &W,
    part: Draw<O::Key, O::Focus, W, C>,
    name: fn(&O::Key) -> String,
    lift: fn(&O::Key, C) -> M,
) -> Rows<O::Key, O::Focus, W, C, M>
where
    O: Optic<A>,
    O::Focus: Clone,
    W: Clone,
{
    let seat = |key: O::Key| {
        let focus = optic.at(a, &key)?.clone();
        let held = Held::from(optic.mark(a, &key, now));
        Some(Rc::new((key, focus, held)))
    };
    Rows {
        part,
        name,
        lift,
        with: with.clone(),
        seats: optic.keys(a).into_iter().filter_map(seat).collect(),
    }
}
