//! What is remembered at most once for each key.

use serde::{Deserialize, Serialize};

/// A value that says for itself what it is about.
pub(crate) trait About {
    /// Both say something about the same thing, so the later takes the place of the earlier.
    fn same(&self, other: &Self) -> bool;
}

/// Two are equal where they hold the same values: the order means nothing.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(transparent)]
pub(crate) struct Once<T>(Vec<T>);

impl<T> Default for Once<T> {
    fn default() -> Once<T> {
        Once(Vec::new())
    }
}

impl<T: PartialEq> PartialEq for Once<T> {
    fn eq(&self, other: &Once<T>) -> bool {
        same_set(&self.0, &other.0)
    }
}

impl<T: Eq> Eq for Once<T> {}

/// Whether two lists that hold nothing twice hold the same.
pub(crate) fn same_set<T: PartialEq>(a: &[T], b: &[T]) -> bool {
    a.len() == b.len() && a.iter().all(|t| b.contains(t))
}

impl<T: About> Once<T> {
    pub(crate) fn iter(&self) -> impl Iterator<Item = &T> {
        self.0.iter()
    }

    pub(crate) fn put(&mut self, new: T) {
        match self.0.iter_mut().find(|t| t.same(&new)) {
            Some(old) => *old = new,
            None => self.0.push(new),
        }
    }

    pub(crate) fn keep(&mut self, f: impl Fn(&T) -> bool) {
        self.0.retain(f);
    }

    /// Whether nothing is said twice, which a stored value may break.
    pub(crate) fn once(&self) -> bool {
        let rest = |i: usize| self.0.iter().skip(i + 1);
        let mut all = self.0.iter().enumerate();
        all.all(|(i, t)| !rest(i).any(|other| other.same(t)))
    }
}
