//! One value for each place of each layer that has a row.

use std::ops::Range;

use crate::layer::{At, Id};
use crate::set::{Member, Set};

#[derive(Clone)]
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

    /// Adds the row of the next layer.
    pub fn push<K: Member<S>>(&mut self, row: impl IntoIterator<Item = K>) {
        let values = K::rows_mut(&mut self.rows);
        let begins = values.len();
        values.extend(row);
        self.ranges.push(begins..values.len());
    }

    pub fn row<K: Member<S>>(&self, at: At<K>) -> &[K] {
        let Id(at) = at.id();
        &K::rows(&self.rows)[self.ranges[at].clone()]
    }

    pub fn row_mut<K: Member<S>>(&mut self, at: At<K>) -> &mut [K] {
        let Id(at) = at.id();
        &mut K::rows_mut(&mut self.rows)[self.ranges[at].clone()]
    }
}
