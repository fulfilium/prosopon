//! A canvas for the scene that draws with `tiny-skia`, on the CPU.

use scene::{Canvas, Point, Rect};
use tiny_skia::{Color, Paint, PixmapMut, Transform};

/// The colour of a typeset layer's squares.
const INK: u32 = 0xe8e8_e8ff;

/// Draws a scene onto a pixmap, scaled from the scene's points to its pixels.
pub struct Skia<'a, 'p> {
    pixmap: &'a mut PixmapMut<'p>,
    scale: Transform,
}

impl<'a, 'p> Skia<'a, 'p> {
    pub fn new(pixmap: &'a mut PixmapMut<'p>, scale: f32) -> Self {
        Self {
            pixmap,
            scale: Transform::from_scale(scale, scale),
        }
    }

    /// Fills `rect`, which draws nothing when it has no area.
    fn paint(&mut self, rect: Rect, rgba: u32) {
        let [r, g, b, a] = rgba.to_be_bytes();
        let mut paint = Paint::default();
        paint.set_color(Color::from_rgba8(r, g, b, a));
        if let Some(rect) = tiny_skia::Rect::from_xywh(rect.x, rect.y, rect.w, rect.h) {
            self.pixmap.fill_rect(rect, &paint, self.scale, None);
        }
    }
}

impl Canvas<Vec<Rect>> for Skia<'_, '_> {
    fn fill(&mut self, rect: Rect, rgba: u32) {
        self.paint(rect, rgba);
    }

    fn layer(&mut self, at: Point, layer: &Vec<Rect>) {
        for square in layer {
            self.paint(
                Rect {
                    x: at.x + square.x,
                    y: at.y + square.y,
                    ..*square
                },
                INK,
            );
        }
    }
}
