//! Values as bits, so that a zero has its sign and NaN is itself. Which NaN it is differs from one platform to another.

use crate::circuit::Node;
use crate::layer::{At, Kind, Layer};
use crate::store::Store;

pub trait Bits: Kind {
    fn bits(self) -> u64;
    fn from_bits(bits: u64) -> Self;
}

impl Bits for f32 {
    fn bits(self) -> u64 {
        u64::from(if self.is_nan() { f32::NAN } else { self }.to_bits())
    }

    fn from_bits(bits: u64) -> f32 {
        f32::from_bits(u32::try_from(bits).expect("the bits of an f32"))
    }
}

impl Bits for f64 {
    fn bits(self) -> u64 {
        if self.is_nan() { f64::NAN } else { self }.to_bits()
    }

    fn from_bits(bits: u64) -> f64 {
        f64::from_bits(bits)
    }
}

impl Bits for bool {
    fn bits(self) -> u64 {
        u64::from(self)
    }

    fn from_bits(bits: u64) -> bool {
        bits == 1
    }
}

/// What `store` holds for a layer, for each of its places.
pub fn row(store: &Store, (id, node): (crate::Id, &Node)) -> Vec<u64> {
    let bits = |place| match node.layer {
        Layer::Narrow(_) => store.get(At::<f32>::new(id), place).bits(),
        Layer::Wide(_) => store.get(At::<f64>::new(id), place).bits(),
        Layer::Truth(_) => store.get(At::<bool>::new(id), place).bits(),
    };
    (0..node.places).map(bits).collect()
}
