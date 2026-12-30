//! One value for each place of each layer that has a row.

use std::ops::Range;

use crate::layer::{At, Id};
use crate::set::{Member, Set};

pub struct Store<S: Set> {
    /// The row of each layer, among the values of its kind.
    ranges: Vec<Range<usize>>,
    rows: S::Rows,
}

impl<S: Set> Store<S> {
    /// It has no row yet, and room for those of `layers` layers.
    #[must_use]
    pub fn new(layers: usize) -> Self {
        Store {
            ranges: Vec::with_capacity(layers),
            rows: S::Rows::default(),
        }
    }

    /// Room for a row of each of `layers` layers, in any order: each has no places until it is [given](Self::give) some.
    #[must_use]
    pub fn bare(layers: usize) -> Self {
        Store {
            ranges: vec![0..0; layers],
            rows: S::Rows::default(),
        }
    }

    /// The row of the layer `at` of a [bare](Self::bare) store.
    pub fn give<K: Member<S>>(&mut self, at: Id, row: impl IntoIterator<Item = K>) {
        let values = K::rows_mut(&mut self.rows);
        let begins = values.len();
        values.extend(row);
        self.ranges[at.0] = begins..values.len();
    }

    /// Adds the row of the next layer.
    pub fn push<K: Member<S>>(&mut self, row: impl IntoIterator<Item = K>) {
        let values = K::rows_mut(&mut self.rows);
        let begins = values.len();
        values.extend(row);
        self.ranges.push(begins..values.len());
    }

    pub fn row<K: Member<S>, Heard>(&self, at: &At<K, Heard>) -> &[K] {
        let Id(at) = at.id();
        &K::rows(&self.rows)[self.ranges[at].clone()]
    }

    pub fn row_mut<K: Member<S>>(&mut self, at: At<K>) -> &mut [K] {
        let Id(at) = at.id();
        &mut K::rows_mut(&mut self.rows)[self.ranges[at].clone()]
    }
}
