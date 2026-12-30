//! Where a line stands, and where a viewport draws it.

use std::num::NonZeroU16;
use std::ops::Range;

use serde::{Deserialize, Serialize};

use super::px::Px;

/// Where a line stands: a fraction of the whole width, or height, of the desk, in parts of
/// `Place::PARTS`. The whole, and not the row that holds the line: when an outer line moves, the
/// lines inside the panes beside it stay where they are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "u16", into = "u16")]
pub struct Place(u16);

impl Place {
    /// Every number from 1 to 10 divides it, so thirds and quarters are exact, and a whole pixel
    /// comes back from its place in every viewport up to this many pixels long.
    pub const PARTS: u16 = 5040;
    pub(crate) const START: Place = Place(0);
    pub(crate) const END: Place = Place(Place::PARTS);

    /// `part` of `whole` equal parts, to the nearest place: `Place::of(1, 3)` is a third. The end,
    /// where `part` is past `whole`.
    #[must_use]
    pub fn of(part: u16, whole: NonZeroU16) -> Place {
        let whole = u64::from(whole.get());
        Place::nearest(u64::from(part) * u64::from(Place::PARTS), whole)
    }

    /// The place `parts` parts from the start, as `parts` answers it; `None` past the end.
    #[must_use]
    pub fn at(parts: u16) -> Option<Place> {
        (parts <= Place::PARTS).then_some(Place(parts))
    }

    #[must_use]
    pub fn parts(self) -> u16 {
        self.0
    }

    /// `x / of`, to the nearest part.
    fn nearest(x: u64, of: u64) -> Place {
        u16::try_from(rounded(x, of)).map_or(Place::END, |p| Place(p.min(Place::PARTS)))
    }
}

impl TryFrom<u16> for Place {
    type Error = String;

    fn try_from(parts: u16) -> Result<Place, String> {
        Place::at(parts).ok_or_else(|| format!("{parts} parts of {}", Place::PARTS))
    }
}

impl From<Place> for u16 {
    fn from(place: Place) -> u16 {
        place.0
    }
}

fn rounded(x: u64, of: u64) -> u64 {
    (x + of / 2) / of.max(1)
}

/// The part of the whole between two places, the first not after the second.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Span {
    pub from: Place,
    pub to: Place,
}

impl Span {
    pub(crate) const WHOLE: Span = Span {
        from: Place::START,
        to: Place::END,
    };

    pub(crate) fn parts(self) -> u16 {
        self.to.0.saturating_sub(self.from.0)
    }

    pub(crate) fn clamp(self, p: Place) -> Place {
        p.max(self.from).min(self.to)
    }

    /// Strictly inside: a line here leaves both sides something.
    pub(crate) fn holds(self, p: Place) -> bool {
        self.from < p && p < self.to
    }

    /// `part` of `whole` equal parts of this span.
    pub(crate) fn divided(self, part: u32, whole: u32) -> Place {
        let whole = u64::from(whole.max(1));
        let x = u64::from(self.from.0) * whole + u64::from(self.parts()) * u64::from(part);
        self.clamp(Place::nearest(x, whole))
    }

    /// The place as far along `to` as `p` is along this span.
    pub(crate) fn carried(self, p: Place, to: Span) -> Place {
        to.divided(
            u32::from(p.0.saturating_sub(self.from.0)),
            u32::from(self.parts()),
        )
    }
}

/// What takes places to pixels: a span of places drawn over a length of pixels. The whole is drawn
/// over the desk's rectangle, and a turned row's span over the pane it has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Scale {
    pub span: Span,
    pub start: Px,
    pub length: Px,
}

impl Scale {
    pub(crate) fn px(self, p: Place) -> Px {
        let parts = u64::from(self.span.parts());
        let along = u64::from(p.0.saturating_sub(self.span.from.0)) * u64::from(self.length.0);
        self.start + Px::saturating(rounded(along, parts))
    }

    /// The place drawn nearest `x`. It is drawn at `x` itself where the span has as many parts as
    /// the length has pixels, and else at most half a part and half a pixel from it.
    pub(crate) fn place(self, x: Px) -> Place {
        let along = u64::from((x - self.start).0) * u64::from(self.span.parts());
        let from = u64::from(self.span.from.0);
        let length = u64::from(self.length.0.max(1));
        self.span
            .clamp(Place::nearest(from * length + along, length))
    }

    /// `place`, but the one beside it where that one is drawn outside `within`.
    pub(crate) fn place_in(self, x: Px, within: &Range<Px>) -> Place {
        let p = self.place(x);
        let to = if self.px(p) > within.end {
            Place(p.0.saturating_sub(1))
        } else if self.px(p) < within.start {
            Place(p.0.saturating_add(1))
        } else {
            p
        };
        self.span.clamp(to)
    }
}

/// Where the lines of a row are drawn: each `at` its place, unless a pane would be under its least
/// length. `leasts` has one length more than `at` has lines, each with the part of the lines'
/// width that the pane gives, and `drawn` is what the row has. The lines are pushed once forward,
/// each to a least length after the one before it, and once backward; where every pane has room
/// nothing changes.
pub(crate) fn stand(at: &[Px], leasts: &[Px], drawn: Range<Px>) -> Vec<Px> {
    let mut low = drawn.start;
    let mut out: Vec<Px> = at
        .iter()
        .zip(leasts)
        .map(|(&x, &least)| {
            low = x.max(low + least);
            low
        })
        .collect();
    let mut high = drawn.end;
    for (x, &least) in out.iter_mut().zip(leasts.iter().skip(1)).rev() {
        high = (*x).min(high - least);
        *x = high;
    }
    out
}
