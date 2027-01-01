//! What a page declares about itself, and its address.

use std::fmt::Debug;
use std::num::{NonZeroU8, NonZeroU32};

use super::px::{Axis, Px, Rect};

/// What a page declares to the picture, which reads it and never computes it.
pub trait Page: Clone + Eq {
    type Kind: Copy + Eq + Debug;
    /// A line between two pages belongs to their two kinds: where a person put it once, it stands
    /// between every two such pages.
    fn kind(&self) -> Self::Kind;
    fn shape(&self) -> Shape;
    /// Its part of the room beside another page, where nobody put the line between the two.
    fn share(&self) -> Share;
    /// The text it is a part of: two pages of one text are one running page, which is told where to
    /// stand (`kept`).
    #[must_use]
    fn text(&self) -> Self {
        self.clone()
    }
}

/// A page that belongs to an application: what the acts read, and a bare address.
pub trait Home: Page {
    /// The page this one is opened from; an application's first page answers itself.
    ///
    /// Contract: followed, it reaches a page that answers itself, which names the application.
    #[must_use]
    fn home(&self) -> Self;
}

/// A page that has an address: what `print` and `parse` read.
///
/// Contract: `parse(&p.print()) == Some(p)`, and the print holds only characters that a browser
/// leaves alone in a fragment, and no `~`.
pub trait Address: Home {
    fn print(&self) -> String;
    /// `None` for a string that names no page.
    fn parse(s: &str) -> Option<Self>;
    /// The page that `link` leads to, where `link` is written in this page. An application reads its
    /// own links, so in a sum of applications (`Application`) this page's own one does.
    #[must_use]
    fn follow(&self, link: &str) -> Option<Self> {
        Self::parse(link)
    }
}

/// How a page fills a rectangle: a flowing page takes all of it and reads well from `least` wide;
/// a paged one is typeset to a fixed page and drawn at the largest size of its ratio inside it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    Flows { least: Px },
    Paged { least: Px, ratio: Ratio },
}

/// Width to height.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ratio {
    pub w: NonZeroU32,
    pub h: NonZeroU32,
}

impl Shape {
    /// The least comfortable length along `axis`; `tall` is the height of a flowing page.
    pub(crate) fn least(self, axis: Axis, tall: Px) -> Px {
        match (axis, self) {
            (Axis::Across, Shape::Flows { least } | Shape::Paged { least, .. }) => least,
            (Axis::Down, Shape::Flows { .. }) => tall,
            (Axis::Down, Shape::Paged { least, ratio }) => {
                let h = u64::from(least.0) * u64::from(ratio.h.get());
                Px::saturating(u128::from(h.div_ceil(u64::from(ratio.w.get()))))
            }
        }
    }

    /// Where the page stands in `rect`: all of it, or the largest box of its ratio, centred.
    pub(crate) fn fill(self, rect: Rect) -> Rect {
        let ratio = match self {
            Shape::Flows { .. } => return rect,
            Shape::Paged { ratio, .. } => ratio,
        };
        let (rw, rh) = (u128::from(ratio.w.get()), u128::from(ratio.h.get()));
        let (w, h) = (u128::from(rect.w.0), u128::from(rect.h.0));
        let (w, h) = if w * rh <= h * rw {
            (rect.w, Px::saturating(w * rh / rw))
        } else {
            (Px::saturating(h * rw / rh), rect.h)
        };
        Rect {
            x: rect.x + Px((rect.w - w).0 / 2),
            y: rect.y + Px((rect.h - h).0 / 2),
            w,
            h,
        }
    }
}

/// A page's part of the room beside another, as a weight from 1 to 255 against
/// the other page's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Share(NonZeroU8);

impl Share {
    pub const ONE: Share = Share(NonZeroU8::MIN);
    pub const TWO: Share = Share(NonZeroU8::MIN.saturating_add(1));
    pub const THREE: Share = Share(NonZeroU8::MIN.saturating_add(2));

    /// `None` for 0.
    #[must_use]
    pub fn of(weight: u8) -> Option<Share> {
        NonZeroU8::new(weight).map(Share)
    }

    #[must_use]
    pub fn weight(self) -> u8 {
        self.0.get()
    }
}
