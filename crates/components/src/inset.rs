use serde::{Deserialize, Deserializer, Serialize};
use ts_rs::TS;

/// What the on-screen keyboard covers. This is how much of the page's foot, in points: never negative or infinite. It is made
/// once, where the host reads `visualViewport` (`sources.inset`), so a sheet that stands above the keyboard does sums
/// on a plain number.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Serialize, TS)]
#[ts(type = "number")]
pub struct Inset(f64);

impl Inset {
    pub const NONE: Inset = Inset(0.0);

    /// The nearest inset to `x`: a negative number, a number that is no number and an infinite one are none.
    #[must_use]
    pub fn clamped(x: f64) -> Inset {
        if x.is_finite() {
            Inset(x.max(0.0))
        } else {
            Inset::NONE
        }
    }

    #[must_use]
    pub fn get(self) -> f64 {
        self.0
    }
}

impl<'de> Deserialize<'de> for Inset {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Inset, D::Error> {
        f64::deserialize(d).map(Inset::clamped)
    }
}
