//! The pole of the page as signals, without the finger.

use std::f64::consts::FRAC_PI_2;

use circuits::numbers::Sheet;
use circuits::{choose, define, delay, named};
use prosopon_balancingpole::world::{Body, CART, GRAVITY, HALF, POLE, RAIL, TURN};

use crate::fold::Wide;

/// The sine and the cosine of an angle that is not above a right one.
fn turned(x: Wide<'_>) -> (Wide<'_>, Wide<'_>) {
    define("turned", ("x", ("sin", "cos")), x, |_, x| {
        named! {
            let q = x * x;
        }
        let series = |first: u8| {
            let below = |n: u8| f64::from(2 * n + first) * f64::from(2 * n + first + 1);
            let last = 1.0 - q / below(10);
            (0..10).rev().fold(last, |y, n| 1.0 - y * (q / below(n)))
        };
        (x * series(2), series(1))
    })
}

/// `x`, or the end of `-end..=end` that it is past.
fn held(x: Wide<'_>, end: f64) -> Wide<'_> {
    choose(x.above(end), end, choose(x.below(-end), -end, x))
}

/// Where the cart is and how far the pole leans, after a push of `newtons` for each tick of `dt` seconds.
pub fn pole<'p>(p: Sheet<'p>, from: Body, newtons: Wide<'p>, dt: f64) -> (Wide<'p>, Wide<'p>) {
    let Body { cart, pole } = from;
    let first = (
        delay(cart.place),
        delay(cart.speed),
        delay(pole.lean),
        delay(pole.spin),
    );
    p.feedback(first, |(place, speed, lean, spin)| {
        let (speed, spin) = (speed.named("speed"), spin.named("spin"));
        let rod = POLE * HALF;
        let (sine, cosine) = turned(lean);
        named! {
            let free = TURN * (GRAVITY * sine);
            let push = newtons + rod * spin * spin * sine;
            let driven = speed + dt * (push - rod * free * cosine) / (CART + POLE - rod * TURN * cosine * cosine);
            let ahead = place + driven * dt;
            let stops = choose(ahead.above(RAIL), true, ahead.below(-RAIL));
            let moves = choose(stops, 0.0, driven);
            let turns = spin + free * dt - TURN * cosine * (moves - speed);
            let leans = lean + turns * dt;
            let lies = choose(leans.above(FRAC_PI_2), true, leans.below(-FRAC_PI_2));
        }
        let (there, angle) = (held(ahead, RAIL), held(leans, FRAC_PI_2));
        ((there, moves, angle, choose(lies, 0.0, turns)), (there, angle))
    })
}

/// How far it is from zero.
pub fn size(x: Wide<'_>) -> Wide<'_> {
    choose(x.above(0.0), x, 0.0 - x)
}
