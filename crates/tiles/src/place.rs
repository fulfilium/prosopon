//! Where a line stands between its two sides.

use serde::{Deserialize, Serialize};

use super::px::Px;

/// A part of what a line divides, in parts of `Place::PARTS`: the split's rectangle, or the room of
/// two pages. It is never one of the two ends: a line there is `Line::End`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "u16", into = "u16")]
pub struct Place(u16);

impl Place {
    /// Every number from 1 to 10 divides it, so thirds and quarters are exact, and a whole pixel
    /// comes back from its place in every room up to this many pixels long.
    pub const PARTS: u16 = 5040;
    pub const HALF: Place = Place(Place::PARTS / 2);
    /// Where a dragged line settles: the quarters, the thirds and the half.
    pub(crate) const NOTCHES: [Place; 5] = [
        Place(Place::PARTS / 4),
        Place(Place::PARTS / 3),
        Place::HALF,
        Place(Place::PARTS / 3 * 2),
        Place(Place::PARTS / 4 * 3),
    ];

    /// The place `parts` parts from the start; `None` at either end and past it.
    #[must_use]
    pub fn at(parts: u16) -> Option<Place> {
        (0 < parts && parts < Place::PARTS).then_some(Place(parts))
    }

    #[must_use]
    pub fn parts(self) -> u16 {
        self.0
    }

    /// How far from the start of a room of `len` it is drawn.
    pub(crate) fn along(self, len: Px) -> Px {
        let parts = u64::from(Place::PARTS);
        let x = (u64::from(self.0) * u64::from(len.0) + parts / 2) / parts;
        Px::saturating(u128::from(x))
    }

    /// The place drawn nearest to `x` in a room of `len`.
    pub(crate) fn nearest(x: Px, len: Px) -> Place {
        Place::of(u64::from(x.0), u64::from(len.0.max(1)))
    }

    /// The place nearest to `part` of `whole`, which is not zero.
    pub(crate) fn of(part: u64, whole: u64) -> Place {
        let parts = (part * u64::from(Place::PARTS) + whole / 2) / whole;
        Place(u16::try_from(parts).map_or(Place::PARTS - 1, |p| p.clamp(1, Place::PARTS - 1)))
    }
}

impl TryFrom<u16> for Place {
    type Error = String;

    fn try_from(parts: u16) -> Result<Place, String> {
        Place::at(parts).ok_or_else(|| format!("{parts} is not between 0 and {}", Place::PARTS))
    }
}

impl From<Place> for u16 {
    fn from(place: Place) -> u16 {
        place.0
    }
}
