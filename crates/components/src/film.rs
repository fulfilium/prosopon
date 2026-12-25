//! A short film as a part of a page: see `film`.

use std::num::NonZeroU16;

use partnames::Attr::{Class, Data};
use partnames::node::{el, foreign};
use partnames::{Node, Tag};

use crate::catalogue::Catalogued;

/// What the look reads as `--shape`.
pub(crate) const SHAPE: partnames::Attr = Data("prop-shape");

/// How wide a film is to how high, in any unit: its pixels, or `16` to `9`.
///
/// ```
/// use components::Shape;
/// assert!(Shape::of(1080, 1920).is_some());
/// assert!(Shape::of(1080, 0).is_none());
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shape {
    wide: NonZeroU16,
    high: NonZeroU16,
}

impl Shape {
    /// None when a side is 0.
    #[must_use]
    pub fn of(wide: u16, high: u16) -> Option<Shape> {
        Some(Shape {
            wide: NonZeroU16::new(wide)?,
            high: NonZeroU16::new(high)?,
        })
    }
}

/// A short film without sound that starts by itself, and again at its end. It is as wide as its place and has its shape
/// before it loads, and `label` says what it shows to a person who does not see it. For a person who asked for less motion
/// it stands at its first picture until they press "Play". When they leave its place and come back, it goes on from where
/// it was. `source` is a path that the page's door owns.
///
/// ```
/// use components::{Shape, film};
/// let row = Shape::of(16, 9).map(|shape| film::<()>("/films/tide.mp4", "The tide comes in", shape));
/// ```
#[must_use]
pub fn film<A: Clone + 'static>(source: &str, label: &str, shape: Shape) -> Node<A> {
    el(Tag::Div)
        .set(Class, "film")
        .set(SHAPE, format!("{} / {}", shape.wide, shape.high))
        // `web/src/prosopon/film.ts` draws it.
        .child(foreign("prosopon-film", source, label))
        .node()
}

#[must_use]
pub(crate) fn catalogue() -> Vec<Catalogued> {
    // The gallery's door owns no path, so these are films that cannot load.
    let of = |wide, high| {
        Shape::of(wide, high).map(|shape| film("/films/tide.mp4", "The tide comes in", shape))
    };
    crate::catalogue::states(
        "film",
        [("wide, refused", of(16, 9)), ("tall, refused", of(4, 5))]
            .into_iter()
            .filter_map(|(n, f)| Some((n, f?))),
    )
}
