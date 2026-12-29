//! One number for each place of each layer that has a row.

use crate::layer::{At, Kind, Layer};
use crate::program::Node;

#[derive(Clone, Debug)]
pub struct Store {
    /// Where the row of each layer begins, among the values of its kind.
    begins: Vec<usize>,
    narrow: Vec<f32>,
    wide: Vec<f64>,
    truth: Vec<bool>,
}

/// Where a store holds the values of a kind.
pub trait Stored: Sized {
    fn of(store: &Store) -> &Vec<Self>;
    fn of_mut(store: &mut Store) -> &mut Vec<Self>;
}

impl Stored for f32 {
    fn of(store: &Store) -> &Vec<f32> {
        &store.narrow
    }
    fn of_mut(store: &mut Store) -> &mut Vec<f32> {
        &mut store.narrow
    }
}

impl Stored for f64 {
    fn of(store: &Store) -> &Vec<f64> {
        &store.wide
    }
    fn of_mut(store: &mut Store) -> &mut Vec<f64> {
        &mut store.wide
    }
}

impl Stored for bool {
    fn of(store: &Store) -> &Vec<bool> {
        &store.truth
    }
    fn of_mut(store: &mut Store) -> &mut Vec<bool> {
        &mut store.truth
    }
}

impl Store {
    /// A row for each layer that `has` one.
    pub fn new(nodes: &[Node], has: impl Fn(&Node) -> bool) -> Store {
        fn row<K: Kind>(values: &mut Vec<K>, places: usize) -> usize {
            let begins = values.len();
            values.resize(begins + places, K::default());
            begins
        }
        let mut store = Store {
            begins: vec![],
            narrow: vec![],
            wide: vec![],
            truth: vec![],
        };
        for node in nodes {
            let places = if has(node) { node.places } else { 0 };
            let begins = match node.layer {
                Layer::Narrow(_) => row(&mut store.narrow, places),
                Layer::Wide(_) => row(&mut store.wide, places),
                Layer::Truth(_) => row(&mut store.truth, places),
            };
            store.begins.push(begins);
        }
        store
    }

    pub fn get<K: Kind>(&self, at: At<K>, place: usize) -> K {
        K::of(self)[self.begins[at.id().0] + place]
    }

    pub fn set<K: Kind>(&mut self, at: At<K>, place: usize, value: K) {
        let begins = self.begins[at.id().0];
        K::of_mut(self)[begins + place] = value;
    }
}
