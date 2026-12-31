//! Lengths in CSS pixels, and the rectangles of a picture.

use std::ops::{Add, Sub};

use serde::{Deserialize, Serialize};

/// The way things stand one after another: side by side, or one above the other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Axis {
    Across,
    Down,
}

/// One of the two sides of a line: the left or upper one is the first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Side {
    First,
    Second,
}

/// A length in CSS pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Px(pub u32);

impl Add for Px {
    type Output = Px;
    fn add(self, other: Px) -> Px {
        Px(self.0.saturating_add(other.0))
    }
}

/// Stops at zero: a length is never negative.
impl Sub for Px {
    type Output = Px;
    fn sub(self, other: Px) -> Px {
        Px(self.0.saturating_sub(other.0))
    }
}

impl Px {
    /// A length past `u32::MAX` px stops there, as `+` does.
    pub(crate) fn saturating(x: u128) -> Px {
        Px(u32::try_from(x).unwrap_or(u32::MAX))
    }

    /// The parts of a gap of this width before its line and after it.
    pub(crate) fn halves(self) -> (Px, Px) {
        let half = Px(self.0 / 2);
        (half, self - half)
    }
}

/// A width and a height.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Size {
    pub w: Px,
    pub h: Px,
}

impl Size {
    pub(crate) fn length(self, axis: Axis) -> Px {
        match axis {
            Axis::Across => self.w,
            Axis::Down => self.h,
        }
    }
}

/// `x` and `y` from the top left corner of the desktop.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rect {
    pub x: Px,
    pub y: Px,
    pub w: Px,
    pub h: Px,
}

impl Rect {
    /// The axis of the longer side.
    pub(crate) fn longer(self) -> Axis {
        if self.w >= self.h {
            Axis::Across
        } else {
            Axis::Down
        }
    }

    pub(crate) fn start(self, axis: Axis) -> Px {
        match axis {
            Axis::Across => self.x,
            Axis::Down => self.y,
        }
    }

    pub(crate) fn end(self, axis: Axis) -> Px {
        self.start(axis) + self.length(axis)
    }

    pub(crate) fn length(self, axis: Axis) -> Px {
        match axis {
            Axis::Across => self.w,
            Axis::Down => self.h,
        }
    }

    /// The part of it from `from` to `to` along `axis`, both in the desktop's frame.
    pub(crate) fn part(self, axis: Axis, from: Px, to: Px) -> Rect {
        let from = from.min(self.end(axis));
        let len = to.min(self.end(axis)) - from;
        match axis {
            Axis::Across => Rect {
                x: from,
                w: len,
                ..self
            },
            Axis::Down => Rect {
                y: from,
                h: len,
                ..self
            },
        }
    }

    /// The two sides of a line whose middle is at `at`, with the gap taken from both.
    pub(crate) fn parted(self, axis: Axis, at: Px, gap: Px) -> (Rect, Rect) {
        let (before, after) = gap.halves();
        (
            self.part(axis, self.start(axis), at - before),
            self.part(axis, at + after, self.end(axis)),
        )
    }

    /// A strip of `len` at the side `side` of it, and the rest.
    pub(crate) fn strip(self, axis: Axis, side: Side, len: Px) -> (Rect, Rect) {
        let (start, end) = (self.start(axis), self.end(axis));
        match side {
            Side::First => (
                self.part(axis, start, start + len),
                self.part(axis, start + len, end),
            ),
            Side::Second => {
                let cut = start.max(end - len);
                (self.part(axis, cut, end), self.part(axis, start, cut))
            }
        }
    }
}
