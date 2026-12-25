//! A scene as numbers, for a canvas in another language: a browser's canvas is drawn by the page's script, which
//! `web/src/prosopon/canvas.ts` is.

use std::convert::Infallible;

use crate::{Affine, Item, Look, Scene, Share};

/// The numbers of one fill in [`Scene::fills`].
pub const FILL: usize = 12;

impl<N> Scene<N, Infallible> {
    /// Every fill that is drawn, in order, each as [`FILL`] words: the six numbers `a` to `f` of the [`Affine`] that
    /// places it, `x`, `y`, `w`, `h` and `round` of its rectangle, each the bits of an `f32`, and its colour, `0xrrggbbaa`
    /// with the groups' opacity in its alpha. A scene that has no layers says so in its type; words stand on a page as
    /// the page's own text.
    #[must_use]
    pub fn fills(&self) -> Vec<u32> {
        let mut words = Vec::with_capacity(self.items.len() * FILL);
        self.each_drawn(Look::PLAIN, &mut |look, item| match *item {
            Item::Fill {
                rect, round, rgba, ..
            } => {
                let Affine { a, b, c, d, e, f } = look.to;
                let numbers = [a, b, c, d, e, f, rect.x, rect.y, rect.w, rect.h, round];
                words.extend(numbers.map(f32::to_bits));
                words.push(faded(rgba, look.opacity));
            }
            Item::Layer { content, .. } => match content {},
            Item::Group(_) => {}
        });
        words
    }
}

/// The colour with `opacity` of its alpha, to the nearest of the 256.
fn faded(rgba: u32, opacity: Share) -> u32 {
    let [r, g, b, alpha] = rgba.to_be_bytes();
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a share of a byte is a byte"
    )]
    let alpha = (f64::from(alpha) * opacity.get()).round() as u8;
    u32::from_be_bytes([r, g, b, alpha])
}
