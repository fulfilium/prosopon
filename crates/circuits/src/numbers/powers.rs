//! The exponential, the logarithm and the power, written in the language, so that they have the same bits on each platform.

use std::f64::consts::{LN_2, SQRT_2};

use clocked::Clock;

use super::Signal;
use crate::{choose, define, named};

impl<C: Clock> Signal<'_, C, f64> {
    /// The definition `exp`: its exponential.
    #[must_use]
    pub fn exp(self) -> Self {
        define("exp", ("x", "out"), self, |_, x| {
            named! {
                let whole = (x / LN_2 + 0.5).floor();
                let r = x - whole * LN_2;
                let series = (1..13_u8)
                    .rev()
                    .fold(1.0 + 1.0 * r / 13.0, |y, n| 1.0 + y * r / f64::from(n));
            }
            series.scale(whole)
        })
    }

    /// The definition `ln`: its natural logarithm, where it is a normal number above 0. Elsewhere it is a number that says
    /// nothing.
    #[must_use]
    pub fn ln(self) -> Self {
        define("ln", ("x", "out"), self, |_, x| {
            named! {
                let near = x.scale(0.0 - x.exponent());
                let above = near.above(SQRT_2);
                let m = choose(above, near / 2.0, near);
                let part = (m - 1.0) / (m + 1.0);
                let q = part * part;
                let series = (0..11_u8)
                    .rev()
                    .fold(0.0 * q + 1.0 / 23.0, |y, n| y * q + 1.0 / f64::from(2 * n + 1));
                let whole = choose(above, x.exponent() + 1.0, x.exponent());
            }
            whole * LN_2 + 2.0 * part * series
        })
    }

    /// The definition `power`: it to the `y`, where it is a normal number above 0.
    #[must_use]
    pub fn power(self, y: Self) -> Self {
        define("power", (("x", "y"), "out"), (self, y), |_, (x, y)| {
            (y * x.ln()).exp()
        })
    }
}
