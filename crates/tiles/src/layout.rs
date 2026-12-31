//! Where each window stands: the tree, drawn in a rectangle. It reads no page.

use super::desktop::Rank;
use super::measures::Measures;
use super::place::Place;
use super::px::{Axis, Px, Rect, Side};
use super::tree::{Line, Split, Tree};

pub(crate) enum Laid<'t> {
    Window(Rank, Rect),
    /// Both sides are drawn, with the line at `at`.
    Both {
        cut: Cut<'t>,
        at: Px,
        sides: Box<(Laid<'t>, Laid<'t>)>,
    },
    /// One side is drawn, in all of the split's rectangle, and the side `waits` is not.
    One {
        cut: Cut<'t>,
        waits: Side,
        shown: Box<Laid<'t>>,
    },
}

/// A split in its rectangle.
#[derive(Clone, Copy)]
pub(crate) struct Cut<'t> {
    pub split: &'t Split<Rank>,
    pub axis: Axis,
    pub rect: Rect,
}

/// The tree drawn in `rect`.
pub(crate) fn lay<'t>(tree: &'t Tree<Rank>, rect: Rect, m: &Measures) -> Laid<'t> {
    split(tree, rect, rect, m)
}

/// Whether both sides of a line at `at` have `least` or more along `axis`.
pub(crate) fn has_room(rect: Rect, axis: Axis, at: Px, gap: Px, least: Px) -> bool {
    let (first, second) = rect.parted(axis, at, gap);
    first.length(axis) >= least && second.length(axis) >= least
}

/// Whether both sides of `rect` have the smallest size with the line in the middle, so that a side
/// that waits can be pulled into sight.
pub(crate) fn opens(rect: Rect, axis: Axis, m: &Measures) -> bool {
    let at = rect.start(axis) + Place::HALF.along(rect.length(axis));
    has_room(rect, axis, at, m.divider, m.tight.length(axis))
}

/// `middle` is the rectangle that the tree would have with every line in the middle. It alone gives
/// the axis, so a line that moves turns nothing.
fn split<'t>(tree: &'t Tree<Rank>, rect: Rect, middle: Rect, m: &Measures) -> Laid<'t> {
    let s = match tree {
        Tree::Window(rank) => return Laid::Window(*rank, rect),
        Tree::Split(s) => &**s,
    };
    let axis = middle.longer();
    let cut = Cut {
        split: s,
        axis,
        rect,
    };
    let half = |r: Rect| r.start(axis) + Place::HALF.along(r.length(axis));
    let middles = middle.parted(axis, half(middle), m.divider);
    let tight = m.tight.length(axis);
    let stands = match s.line {
        Line::Free => Some((half(rect), tight.max(m.easy.length(axis)))),
        Line::Put(place) => Some((rect.start(axis) + place.along(rect.length(axis)), tight)),
        Line::End => None,
    };
    if let Some((at, _)) = stands.filter(|&(at, least)| has_room(rect, axis, at, m.divider, least))
    {
        let (first, second) = rect.parted(axis, at, m.divider);
        return Laid::Both {
            cut,
            at,
            sides: Box::new((
                split(&s.first, first, middles.0, m),
                split(&s.second, second, middles.1, m),
            )),
        };
    }
    let (waits, shown, middle) = if s.first.leaves().iter().min() < s.second.leaves().iter().min() {
        (Side::Second, &s.first, middles.0)
    } else {
        (Side::First, &s.second, middles.1)
    };
    Laid::One {
        cut,
        waits,
        shown: Box::new(split(shown, rect, middle, m)),
    }
}

impl Laid<'_> {
    /// The windows that are drawn, in the tree's order.
    pub(crate) fn drawn(&self) -> Vec<Rank> {
        match self {
            Laid::Window(rank, _) => vec![*rank],
            Laid::Both { sides, .. } => [sides.0.drawn(), sides.1.drawn()].concat(),
            Laid::One { shown, .. } => shown.drawn(),
        }
    }

    /// How near the other end of each window its end on `side` may come along `axis`, with every
    /// line inside where it is.
    pub(crate) fn bound(&self, axis: Axis, side: Side, tight: Px) -> Px {
        match self {
            Laid::Window(_, rect) => match side {
                Side::First => rect.end(axis) - tight,
                Side::Second => rect.start(axis) + tight,
            },
            Laid::Both { cut, sides, .. } if cut.axis == axis => match side {
                Side::First => sides.0.bound(axis, side, tight),
                Side::Second => sides.1.bound(axis, side, tight),
            },
            Laid::Both { sides, .. } => {
                let one = sides.0.bound(axis, side, tight);
                let two = sides.1.bound(axis, side, tight);
                match side {
                    Side::First => one.min(two),
                    Side::Second => one.max(two),
                }
            }
            Laid::One { shown, .. } => shown.bound(axis, side, tight),
        }
    }

    /// The lines along `axis` whose rectangle ends where this one does on `side`, and where each is.
    pub(crate) fn along(&self, axis: Axis, side: Side) -> Vec<(Cut<'_>, Px)> {
        match self {
            Laid::Window(..) => Vec::new(),
            Laid::Both { cut, at, sides } if cut.axis == axis => {
                let near = match side {
                    Side::First => &sides.0,
                    Side::Second => &sides.1,
                };
                let mut lines = vec![(*cut, *at)];
                lines.extend(near.along(axis, side));
                lines
            }
            Laid::Both { sides, .. } => {
                [sides.0.along(axis, side), sides.1.along(axis, side)].concat()
            }
            Laid::One { shown, .. } => shown.along(axis, side),
        }
    }
}
