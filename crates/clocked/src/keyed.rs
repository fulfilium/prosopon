//! The keyed list: the routed product whose children are named by the application's keys.

use std::collections::{BTreeMap, BTreeSet, btree_map::Entry};
use std::fmt;

use crate::wiring::Wiring;
use crate::{Circuit, Full, Gone, Id, Part, Pool, Readout, Reset, Tick};

/// A part for each key of a set the owner's store decides, within a capacity of `N`. An event names its key, and
/// only that key's part steps on it. The owner never reaches a part's state: it sees the parts' readings and their
/// outputs, each tagged with its key, and changes the key set with [`Keyed::reconcile`].
///
/// Its lent store is `&S`, the store the rows are read from. `lend`, given at construction, lends each key's part its
/// own entry and nothing more.
pub struct Keyed<K, M: Part, S: ?Sized, const N: usize> {
    pool: Pool<M, N>,
    ids: BTreeMap<K, Id>,
    pub(crate) lend: for<'t> fn(&'t S, &K) -> Option<M::Lent<'t>>,
}

impl<K: Ord, M: Part, S: ?Sized, const N: usize> Keyed<K, M, S, N> {
    /// No keys yet, and `N` parts from `make`, at rest.
    pub fn new(
        make: impl FnMut() -> M,
        lend: for<'t> fn(&'t S, &K) -> Option<M::Lent<'t>>,
    ) -> Self {
        Self {
            pool: Pool::new(make),
            ids: BTreeMap::new(),
            lend,
        }
    }

    /// Drops the keys `keep` refuses: each has its part reset and freed, and the others keep theirs as they are. No
    /// key is added, so it cannot be `Full`.
    pub fn retain(&mut self, mut keep: impl FnMut(&K) -> bool) {
        self.ids.retain(|key, _| keep(key));
        let ids = &self.ids;
        self.pool.retain(|id| ids.values().any(|&held| held == id));
    }

    /// Follows the key set `keys`, in any order and with any repeats. A new key gets a part at rest; a key that has
    /// gone has its part reset and freed; a key that stays keeps its part as it is.
    ///
    /// New keys take parts in key order. When the `N` parts are all held, the first new key that finds none comes
    /// back in `Full`, and it and the new keys after it have no part.
    pub fn reconcile(&mut self, keys: impl IntoIterator<Item = K>) -> Result<(), Full<K>> {
        let keys: BTreeSet<K> = keys.into_iter().collect();
        self.retain(|key| keys.contains(key));
        for key in keys {
            if let Entry::Vacant(place) = self.ids.entry(key) {
                match self.pool.spawn() {
                    Ok(id) => place.insert(id),
                    Err(Full(())) => return Err(Full(place.into_key())),
                };
            }
        }
        Ok(())
    }
}

/// The event for a key steps that key's part, lent its own entry. A key the list does not hold, or one the store has
/// no entry for, answers `Gone`.
impl<K: Ord, M: Part, S: ?Sized + 'static, const N: usize> Circuit for Keyed<K, M, S, N> {
    type Clock = M::Clock;
    type In<'t> = (&'t S, (K, M::Ev));
    type Out = Result<(K, M::Out), Gone>;
    fn step(&mut self, tick: Tick<Self::Clock>, (store, (key, event)): Self::In<'_>) -> Self::Out {
        let id = *self.ids.get(&key).ok_or(Gone)?;
        let lent = (self.lend)(store, &key).ok_or(Gone)?;
        let out = self.pool.held_mut(id).step(tick, (lent, event));
        Ok((key, out))
    }

    /// The part of each held key, by its place in the order of the keys.
    fn wiring(&self) -> Wiring {
        let held = self.ids.values().enumerate();
        Wiring::routed::<Self>(held.map(|(at, &id)| (at.to_string(), self.pool.held(id).wiring())))
    }
}

/// The map from each key to its part's reading.
impl<K: Ord + Clone, M: Part, S: ?Sized + 'static, const N: usize> Readout for Keyed<K, M, S, N> {
    type Reading = BTreeMap<K, M::Reading>;
    fn reading(&self) -> Self::Reading {
        self.ids
            .iter()
            .map(|(key, &id)| (key.clone(), self.pool.held(id).reading()))
            .collect()
    }
}

/// No keys, every part at rest.
impl<K, M: Part, S: ?Sized, const N: usize> Reset for Keyed<K, M, S, N> {
    fn reset(&mut self) {
        self.pool.reset();
        self.ids.clear();
    }
}

impl<K: Ord + Clone, M: Part, S: ?Sized + 'static, const N: usize> Part for Keyed<K, M, S, N> {
    type Lent<'t> = &'t S;
    type Ev = (K, M::Ev);
}

/// A copy holds the same keys, and each key's part in the state it is in.
impl<K: Clone, M: Part + Clone, S: ?Sized, const N: usize> Clone for Keyed<K, M, S, N> {
    fn clone(&self) -> Self {
        Self {
            pool: self.pool.clone(),
            ids: self.ids.clone(),
            lend: self.lend,
        }
    }
}

/// Prints the readings, which are what the owner sees of the list.
impl<K: Ord + Clone + fmt::Debug, M: Part, S: ?Sized + 'static, const N: usize> fmt::Debug
    for Keyed<K, M, S, N>
where
    M::Reading: fmt::Debug,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_map().entries(self.reading()).finish()
    }
}
