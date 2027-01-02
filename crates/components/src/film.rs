//! A short film as a part of a page: see `film`.

use std::num::NonZeroU16;

use partnames::Attr::{Class, Data};
use partnames::node::{el, foreign};
use partnames::{Node, Tag};

use crate::catalogue::Catalogued;

/// What the look reads as `--shape`.
pub(crate) const SHAPE: partnames::Attr = Data("prop-shape");

/// How wide a film is to how high. Any unit will do: its pixels, or `16` to `9`.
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

/// A silent film.
///
/// Short, it starts by itself, and again at its end. It is as wide as its place, and its picture has its shape before it loads; `label`
/// says what it shows to a person who does not see it. A tap on the picture stops it and lets it go on. Under the picture
/// are that press again, a line that a finger moves through the film with, one picture back and one on, a quarter of the
/// speed, and the whole screen; a narrow film has the steps and the speed on the whole screen alone. For a person who
/// asked for less motion it starts stopped. When they leave its place and come back, it is as they left it: where it was,
/// stopped or not, slow or not. `source` is a path that the page's door owns.
///
/// ```
/// use components::{Shape, film};
/// let row = Shape::of(16, 9).map(|shape| film::<()>("/tide.mp4", "The tide comes in", shape));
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
