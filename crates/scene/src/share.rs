use serde::{Deserialize, Deserializer, Serialize};
use ts_rs::TS;

/// A fraction of a whole, always in [0, 1]. It is made once, where a number enters from the host. As an `Opacity` it is
/// how much of what is behind shows through.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Serialize, TS)]
#[ts(type = "number")]
pub struct Share(f64);

/// Every share is a number, so each is equal to itself.
impl Eq for Share {}

impl Share {
    pub const EMPTY: Share = Share(0.0);
    pub const FULL: Share = Share(1.0);

    /// The nearest share to `x`; a number that is no number (a division of nothing by nothing) is empty.
    #[must_use]
    pub fn clamped(x: f64) -> Share {
        if x.is_nan() {
            Share::EMPTY
        } else {
            Share(x.clamp(0.0, 1.0))
        }
    }

    /// Of `self`, the share `other` makes: a half of a half is a quarter.
    #[must_use]
    pub fn of(self, other: Share) -> Share {
        Share::clamped(self.0 * other.0)
    }

    #[must_use]
    pub fn get(self) -> f64 {
        self.0
    }
}

impl<'de> Deserialize<'de> for Share {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Share, D::Error> {
        f64::deserialize(d).map(Share::clamped)
    }
}

/// How opaque a wrapped part of a scene is: 1 draws it as it is, 0 not at all.
pub type Opacity = Share;
