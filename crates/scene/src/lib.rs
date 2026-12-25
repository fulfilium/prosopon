//! What a frame draws, as `docs/design-machines.md` §7 defines it. A painter builds a [`Scene`] each frame: placed
//! fills, typeset layers named by their content, and the regions a press lands in, each carrying its message.
//! [`Scene::hit`] answers which message a press at a point sends. What moves on its own between frames, a play head
//! or a falling meter, is a [`Behaviour`], sampled at the frame's time. A layer is typeset on a clock of its own and
//! kept in a [`Memo`] by its content; [`Scene::paint`] draws the scene with the memo's layers onto a [`Canvas`], and
//! [`Scene::fills`] writes a scene without layers as numbers, for a page's script to draw.

mod affine;
mod behaviour;
pub mod laws;
mod layer;
mod share;
mod words;

pub use affine::{Affine, Frame, Look};
pub use behaviour::{Behaviour, Time, pure, time};
pub use layer::{Memo, Typeset, Typesetter, typesetting};
pub use share::{Opacity, Share};
pub use words::FILL;

/// A rectangle on the page, in points from its top left. It holds the points of its left and top edges, not of its
/// right and bottom ones, so two rectangles that touch share no point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    #[must_use]
    pub fn holds(self, at: Point) -> bool {
        at.x >= self.x && at.x < self.x + self.w && at.y >= self.y && at.y < self.y + self.h
    }
}

/// A point on the page, in points from its top left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

/// Where a layer is drawn, as the painter names it from one frame to the next: an index below the memo's count of
/// places. While a place's new content is being typeset it draws the layer it drew last.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place(pub usize);

/// One thing drawn, in order: a filled rectangle that `to` places, the layer typeset from `content` with its top left at
/// `at`, or a group, which is a scene of its own drawn inside a [`Frame`] at an opacity.
///
/// A fill placed by `to` is drawn as a group in that frame draws the fill placed by [`Affine::IDENTITY`], and is no box on
/// the heap, so a scene can hold hundreds that turn. It has an [`Affine`] and not a [`Frame`] because it holds no point,
/// and so needs no way back.
#[derive(Clone, Debug, PartialEq)]
pub enum Item<N, C> {
    /// `round` is the radius of the corners, in the rectangle's own points: 0 leaves them sharp, and half the shorter
    /// side or more makes that side a half circle.
    Fill {
        to: Affine,
        rect: Rect,
        round: f32,
        rgba: u32,
    },
    Layer {
        at: Point,
        place: Place,
        content: C,
    },
    Group(Box<Group<N, C>>),
}

/// A part of a scene that moves and fades as one: its own items and regions, in its own coordinates.
#[derive(Clone, Debug, PartialEq)]
pub struct Group<N, C> {
    pub frame: Frame,
    pub opacity: Opacity,
    pub scene: Scene<N, C>,
}

impl<N, C> Group<N, C> {
    /// Whether any of it is drawn or holds a point: a group at opacity 0 is neither.
    #[must_use]
    pub fn shows(&self) -> bool {
        self.opacity != Opacity::EMPTY
    }
}

/// A frame's drawing: its items in the order drawn, and the regions a press lands in, in the same order, each with
/// the message `N` it sends. `C` is what a layer is typeset from. A painter clears and refills one scene each frame,
/// so after the first frame a scene without groups keeps its vectors' storage and allocates nothing; each `Group` is a
/// box with a scene of its own, allocated whenever the frame builds it.
#[derive(Clone, Debug, PartialEq)]
pub struct Scene<N, C> {
    pub items: Vec<Item<N, C>>,
    pub regions: Vec<(Rect, N)>,
}

impl<N, C> Scene<N, C> {
    /// An empty scene with room for `items` items and `regions` regions.
    #[must_use]
    pub fn with_capacity(items: usize, regions: usize) -> Self {
        Self {
            items: Vec::with_capacity(items),
            regions: Vec::with_capacity(regions),
        }
    }

    /// Empties the scene, keeping its storage.
    pub fn clear(&mut self) {
        self.items.clear();
        self.regions.clear();
    }

    /// Calls `each` with every fill and layer that is drawn, in order, and the look it is drawn with, seen from a scene
    /// that is itself drawn with `look`. A group at opacity 0 is not entered.
    pub fn each_drawn(&self, look: Look, each: &mut impl FnMut(Look, &Item<N, C>)) {
        for item in &self.items {
            match item {
                Item::Fill { to, .. } => each(look.placed(*to), item),
                Item::Layer { .. } => each(look, item),
                Item::Group(group) if group.shows() => {
                    group
                        .scene
                        .each_drawn(look.within(group.frame, group.opacity), each);
                }
                Item::Group(_) => {}
            }
        }
    }
}

impl<N: Copy, C> Scene<N, C> {
    /// The message of the last drawn region holding `at`, which is the one on top; nothing when no region holds it.
    /// The regions of a group lie above the scene's own, a later group above an earlier one, and a group holds the
    /// points whose inverse image under its frame its own scene holds. A group at opacity 0 holds none.
    #[must_use]
    pub fn hit(&self, at: Point) -> Option<N> {
        self.items
            .iter()
            .rev()
            .find_map(|item| match item {
                Item::Group(group) if group.shows() => group.scene.hit(group.frame.back(at)),
                Item::Group(_) | Item::Fill { .. } | Item::Layer { .. } => None,
            })
            .or_else(|| {
                self.regions
                    .iter()
                    .rev()
                    .find(|(rect, _)| rect.holds(at))
                    .map(|&(_, n)| n)
            })
    }
}

/// What draws a scene: a window's painter, or a test's record of what was drawn. Each is told the look it is drawn with.
pub trait Canvas<L> {
    /// Fills `rect`, whose corners have the radius `round`. `look` places it: the fill's own placing is in it.
    fn fill(&mut self, look: Look, rect: Rect, round: f32, rgba: u32);
    fn layer(&mut self, look: Look, at: Point, layer: &L);
}

impl<N, C> Scene<N, C> {
    /// Draws each item in order: a fill as it is, a layer as the one `memo` shows at its place. A place that has
    /// shown no layer yet draws nothing.
    pub fn paint<B, T, const Q: usize, const S: usize, const P: usize>(
        &self,
        memo: &Memo<B, T, Q, S, P>,
        canvas: &mut impl Canvas<T::Layer>,
    ) where
        B: clocked::Clock,
        T: Typeset<Content = C>,
    {
        self.each_drawn(Look::PLAIN, &mut |look, item| match *item {
            Item::Fill {
                rect, round, rgba, ..
            } => canvas.fill(look, rect, round, rgba),
            Item::Layer { at, place, .. } => {
                if let Some(layer) = memo.shown(place) {
                    canvas.layer(look, at, layer);
                }
            }
            Item::Group(_) => {}
        });
    }
}

#[cfg(test)]
mod tests {
    use super::{Point, Rect, Scene};

    /// Of two overlapping regions the one drawn last answers where they overlap; each answers alone elsewhere.
    #[test]
    fn the_last_drawn_region_answers() {
        let mut scene = Scene::<char, ()>::with_capacity(0, 2);
        scene.regions.push((
            Rect {
                x: 0.0,
                y: 0.0,
                w: 10.0,
                h: 10.0,
            },
            'a',
        ));
        scene.regions.push((
            Rect {
                x: 5.0,
                y: 5.0,
                w: 10.0,
                h: 10.0,
            },
            'b',
        ));
        let hit = |x, y| scene.hit(Point { x, y });
        assert_eq!(hit(7.0, 7.0), Some('b'));
        assert_eq!(hit(2.0, 2.0), Some('a'));
        assert_eq!(hit(12.0, 12.0), Some('b'));
        assert_eq!(hit(10.0, 2.0), None, "a right edge is outside");
        assert_eq!(hit(20.0, 20.0), None);
    }
}
