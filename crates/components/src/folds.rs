use std::collections::{BTreeMap, BTreeSet};
use std::fmt::{self, Display};
use std::str::FromStr;

use clocked::{Full, Keyed, Readout, Reset, Runner};

use crate::disclosure::Fold;
use crate::disclosure::Press;
use crate::gesture::Events;

/// The folds of one page: a `Fold` for each key the page has set, up to `N` keys. A key nobody set reads as the
/// default the reader gives to `of`.
pub struct Folds<K, const N: usize> {
    keyed: Keyed<K, Fold, (), N>,
    runner: Runner<Events>,
}

impl<K: Ord + Clone, const N: usize> Folds<K, N> {
    /// No key set.
    #[must_use]
    pub fn new() -> Self {
        Self {
            keyed: Keyed::new(|| Fold::Shut, |(), _| Some(())),
            runner: Runner::new(Events),
        }
    }

    /// The fold of `key`, or `unset` when nobody set it.
    #[must_use]
    pub fn of(&self, key: &K, unset: Fold) -> Fold {
        self.keyed.reading().get(key).copied().unwrap_or(unset)
    }

    /// Every fold that was set, shut ones included, each as it stands.
    #[must_use]
    pub fn set_ones(&self) -> BTreeMap<K, Fold> {
        self.keyed.reading()
    }

    /// Sets `key` to `want`. It holds the key first, and presses only when the fold is not already `want`, so a set
    /// is never a flip. When the `N` keys are all held, `key` is not set.
    pub fn set(&mut self, key: K, want: Fold) -> Result<(), Full<K>> {
        let mut keys: Vec<K> = self.keyed.reading().into_keys().collect();
        keys.push(key.clone());
        self.keyed.reconcile(keys)?;
        if self.of(&key, Fold::Shut) != want {
            // The key is held, so the press reaches its fold.
            let _ = self.runner.step(&mut self.keyed, (&(), (key, Press)));
        }
        Ok(())
    }

    /// Holds exactly `pairs`, a later pair for a key over an earlier one. Pairs after the first that finds the keys
    /// full are not set.
    pub fn replace(&mut self, pairs: impl IntoIterator<Item = (K, Fold)>) -> Result<(), Full<K>> {
        self.keyed.reset();
        pairs
            .into_iter()
            .try_for_each(|(key, want)| self.set(key, want))
    }

    /// Keeps the set keys that are among `names`; the others are dropped, and read as unset again.
    pub fn follow(&mut self, names: impl IntoIterator<Item = K>) {
        let names: BTreeSet<K> = names.into_iter().collect();
        self.keyed.retain(|key| names.contains(key));
    }
}

/// A restore shelf keeps the open folds by the keys' printed form.
impl<K: Ord + Clone + Display + FromStr, const N: usize> Folds<K, N> {
    /// The printed keys of the folds that are open, in key order.
    #[must_use]
    pub fn open_names(&self) -> Vec<String> {
        self.keyed
            .reading()
            .into_iter()
            .filter(|&(_, fold)| fold == Fold::Open)
            .map(|(key, _)| key.to_string())
            .collect()
    }

    /// Holds exactly the folds named by `names`, open. A name that does not parse names no key and opens nothing.
    pub fn open_named(
        &mut self,
        names: impl IntoIterator<Item = impl AsRef<str>>,
    ) -> Result<(), Full<K>> {
        self.replace(
            names
                .into_iter()
                .filter_map(|name| name.as_ref().parse().ok())
                .map(|key| (key, Fold::Open)),
        )
    }
}

impl<K: Ord + Clone, const N: usize> Default for Folds<K, N> {
    fn default() -> Self {
        Self::new()
    }
}

/// A copy holds the same keys at the same folds, and its own runner, which starts again: a fold does not read the
/// tick.
impl<K: Clone, const N: usize> Clone for Folds<K, N> {
    fn clone(&self) -> Self {
        Self {
            keyed: self.keyed.clone(),
            runner: Runner::new(Events),
        }
    }
}

impl<K: Ord + Clone + fmt::Debug, const N: usize> fmt::Debug for Folds<K, N> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Folds").field(&self.keyed).finish()
    }
}
