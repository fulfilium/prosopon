//! Where a wrapped part of a scene stands: a plane transform, and how much of it shows.

use crate::{Opacity, Point};

/// A plane transform that keeps lines straight: `(x, y)` goes to `(a·x + c·y + e, b·x + d·y + f)`. Composition with
/// [`Affine::then`] is a monoid whose unit is [`Affine::IDENTITY`]. The laws hold exactly where the products and sums
/// are exact in `f32`, which is where whole numbers and powers of two keep them; elsewhere they hold to rounding.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Affine {
    pub a: f32,
    pub b: f32,
    pub c: f32,
    pub d: f32,
    pub e: f32,
    pub f: f32,
}

impl Affine {
    pub const IDENTITY: Affine = Affine {
        a: 1.0,
        b: 0.0,
        c: 0.0,
        d: 1.0,
        e: 0.0,
        f: 0.0,
    };

    #[must_use]
    pub fn translate(x: f32, y: f32) -> Affine {
        Affine {
            e: x,
            f: y,
            ..Affine::IDENTITY
        }
    }

    #[must_use]
    pub fn scale(x: f32, y: f32) -> Affine {
        Affine {
            a: x,
            d: y,
            ..Affine::IDENTITY
        }
    }

    /// A turn about the origin, by `turns` of a whole one, the way a clock's hand goes.
    #[must_use]
    pub fn turn(turns: f32) -> Affine {
        let (sin, cos) = (turns * std::f32::consts::TAU).sin_cos();
        Affine {
            a: cos,
            b: sin,
            c: -sin,
            d: cos,
            ..Affine::IDENTITY
        }
    }

    /// `self` first, then `next`.
    #[must_use]
    pub fn then(self, next: Affine) -> Affine {
        Affine {
            a: next.a * self.a + next.c * self.b,
            b: next.b * self.a + next.d * self.b,
            c: next.a * self.c + next.c * self.d,
            d: next.b * self.c + next.d * self.d,
            e: next.a * self.e + next.c * self.f + next.e,
            f: next.b * self.e + next.d * self.f + next.f,
        }
    }

    #[must_use]
    pub fn apply(self, at: Point) -> Point {
        Point {
            x: self.a * at.x + self.c * at.y + self.e,
            y: self.b * at.x + self.d * at.y + self.f,
        }
    }

    /// The transform that undoes this one; none when this one flattens the plane onto a line or a point.
    #[must_use]
    pub fn inverse(self) -> Option<Affine> {
        let det = self.a * self.d - self.b * self.c;
        (det.is_finite() && det != 0.0).then(|| Affine {
            a: self.d / det,
            b: -self.b / det,
            c: -self.c / det,
            d: self.a / det,
            e: (self.c * self.f - self.d * self.e) / det,
            f: (self.b * self.e - self.a * self.f) / det,
        })
    }
}

impl Default for Affine {
    fn default() -> Self {
        Affine::IDENTITY
    }
}

/// An [`Affine`] that has an inverse, held with it: an inverse is made once, where the frame is, and a point's
/// inverse image is then one application.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    forward: Affine,
    back: Affine,
}

impl Frame {
    pub const IDENTITY: Frame = Frame {
        forward: Affine::IDENTITY,
        back: Affine::IDENTITY,
    };

    /// The frame of `affine`, or none when it has no inverse, which draws nothing and holds no point.
    #[must_use]
    pub fn of(affine: Affine) -> Option<Frame> {
        affine.inverse().map(|back| Frame {
            forward: affine,
            back,
        })
    }

    #[must_use]
    pub fn forward(self) -> Affine {
        self.forward
    }

    /// The point of the wrapped part that lands on `at`.
    #[must_use]
    pub fn back(self, at: Point) -> Point {
        self.back.apply(at)
    }
}

/// What a canvas is told with each fill and layer: where the wrapped parts around it put it, and how much of it shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub to: Affine,
    pub opacity: Opacity,
}

impl Look {
    pub const PLAIN: Look = Look {
        to: Affine::IDENTITY,
        opacity: Opacity::FULL,
    };

    /// The look of what `to` places, itself seen with this look.
    #[must_use]
    pub fn placed(self, to: Affine) -> Look {
        Look {
            to: to.then(self.to),
            ..self
        }
    }

    /// The look of what is inside `frame` at `opacity`, itself seen with this look.
    #[must_use]
    pub fn within(self, frame: Frame, opacity: Opacity) -> Look {
        Look {
            opacity: opacity.of(self.opacity),
            ..self.placed(frame.forward())
        }
    }
}
