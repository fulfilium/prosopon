//! The fixed step: a periodic clock advanced by elapsed wall time, so a machine whose state depends on its rate (an
//! Euler step differs at 60 and 120 Hz) steps at its own rate whatever the frame rate.

use std::marker::PhantomData;
use std::num::NonZeroUsize;

use crate::{Periodic, Runner, Ticks};

const NS: u128 = 1_000_000_000;

/// A runner of a periodic clock driven by elapsed nanoseconds. The time not yet a whole tick is kept as an integer,
/// in nanosecond-ticks (`elapsed_ns · RATE`, a tick per 10⁹), so no time is lost to rounding however the elapsed time
/// is split.
pub struct Fixed<C> {
    runner: Runner<C>,
    /// Below 10⁹.
    phase: u32,
    most: NonZeroUsize,
}

/// What one advance owes: the ticks to step now, how far the clock is between its last tick and the next, and how
/// many whole ticks were dropped because the advance owed more than its most.
#[must_use = "ticks not stepped are lost: the runner has counted them"]
pub struct Due<C> {
    pub ticks: Ticks<C>,
    pub alpha: Alpha<C>,
    pub dropped: u64,
}

/// How far `C` is from its last tick to its next, in [0, 1). Only [`Fixed`] makes one.
pub struct Alpha<C> {
    /// Below 10⁹.
    phase: u32,
    clock: PhantomData<fn() -> C>,
}

impl<C> Clone for Alpha<C> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<C> Copy for Alpha<C> {}

impl<C> Alpha<C> {
    #[must_use]
    #[allow(clippy::cast_precision_loss)]
    #[allow(clippy::cast_possible_truncation)]
    pub fn get(self) -> f32 {
        (f64::from(self.phase) / 1e9) as f32
    }
}

impl<C: Periodic> Fixed<C> {
    /// `runner`'s clock, advanced at most `most` ticks at a time: a frame owing more drops the excess.
    #[must_use]
    pub const fn new(runner: Runner<C>, most: NonZeroUsize) -> Self {
        const { assert!(C::RATE <= 1_000_000_000, "a tick is at least a nanosecond") };
        Self {
            runner,
            phase: 0,
            most,
        }
    }

    /// `elapsed_ns` more of wall time: the whole ticks it completes, up to the most, and the fraction left.
    // `owed / NS` is at most `elapsed_ns + 1`, since RATE is at most 10⁹; `owed % NS` is below 10⁹; `stepped` is at
    // most `most`.
    #[allow(clippy::cast_possible_truncation)]
    pub fn advance(&mut self, elapsed_ns: u64) -> Due<C> {
        let owed = u128::from(self.phase) + u128::from(elapsed_ns) * u128::from(C::RATE);
        let whole = (owed / NS) as u64;
        self.phase = (owed % NS) as u32;
        let stepped = whole.min(self.most.get() as u64);
        Due {
            ticks: self.runner.block(stepped as usize),
            alpha: Alpha {
                phase: self.phase,
                clock: PhantomData,
            },
            dropped: whole - stepped,
        }
    }
}
