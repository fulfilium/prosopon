//! Written by Typst from `looks/typst-design.typ`; do not edit. `nix run .#typst-design` writes it again.

use crate::look::{Need, Ramp, oklch};

/// `ramps.maroon`
pub const MAROON: Ramp = Ramp::between(oklch(0.0, 0.24, 5.0), oklch(1.0, 0.02, 20.0));

/// How far the hue of a `ramp-from` turns, in degrees.
pub const TURN: f64 = 15.0;

/// The chroma at the light end of a `ramp-from`.
pub const PALE_END: f64 = 0.02;

/// `stops.strong`
pub const STRONG: f64 = 0.3;

/// `stops.line`
pub const LINE: f64 = 0.8;

/// `stops.rule`
pub const RULE: f64 = 0.9;

/// `stops.fill`
pub const FILL: f64 = 0.97;

/// `quietness`
pub const QUIETNESS: f64 = 0.35;

/// How many times farther `quiet-dark` stands from its paper than `quiet` from white.
pub const NIGHT: f64 = 1.6;

/// `legibility`
pub const LEGIBILITY: f64 = 0.4;

/// `text-needs.small`
pub const SMALL: Need = Need {
    lc: 90.0,
    ratio: 7.0,
};

/// `text-needs.body`
pub const BODY: Need = Need {
    lc: 75.0,
    ratio: 7.0,
};

/// `text-needs.subhead`
pub const SUBHEAD: Need = Need {
    lc: 60.0,
    ratio: 4.5,
};

/// `text-needs.headline`
pub const HEADLINE: Need = Need {
    lc: 45.0,
    ratio: 3.0,
};

/// `ratio`
pub const RATIO: f64 = 1.2;

/// The space after each letter of a `label-text`, in em.
pub const TRACKING: f64 = 0.14;

/// What Typst shows of one ramp: `shade` at `STRONG`, then `quiet` and `quiet-dark` at `FILL`, `RULE` and `LINE`.
#[cfg(test)]
pub struct Tones {
    pub ramp: Ramp,
    pub strong: &'static str,
    pub day: [&'static str; 3],
    pub night: [&'static str; 3],
}

#[cfg(test)]
/// The lightness of `paper-dark`, on which `night` stands.
pub const PAPER_DARK: f64 = 0.209_756;

#[cfg(test)]
pub const TONES: [Tones; 5] = [
    Tones {
        ramp: Ramp::between(oklch(0.0, 0.24, 5.0), oklch(1.0, 0.02, 20.0)),
        strong: "#6a001a",
        day: ["#fcf2f2", "#f5d5d5", "#e4aeaf"],
        night: ["#2b2020", "#543737", "#8d5d5e"],
    },
    Tones {
        ramp: Ramp::between(oklch(0.12, 0.18, 50.0), oklch(1.0, 0.02, 60.0)),
        strong: "#762600",
        day: ["#fbf5f0", "#f2dece", "#e0bea5"],
        night: ["#2a221b", "#4e3b2d", "#83644e"],
    },
    Tones {
        ramp: Ramp::between(oklch(0.0, 0.116, 256.0), oklch(1.0, 0.116, 256.0)),
        strong: "#002b66",
        day: ["#f1f6fc", "#cfe0f6", "#a1c0eb"],
        night: ["#1e242c", "#2c415d", "#3d6dab"],
    },
    Tones {
        ramp: Ramp::through(oklch(0.52, 0.19, 257.0)),
        strong: "#0063d3",
        day: ["#f6f8fd", "#e1e8f9", "#c2d2f2"],
        night: ["#20232c", "#353f57", "#586b94"],
    },
    Tones {
        ramp: Ramp::through(oklch(0.7, 0.05, 140.0)),
        strong: "#8ea789",
        day: ["#f9fcf9", "#eaf4eb", "#d7e8d8"],
        night: ["#1e261f", "#374339", "#617162"],
    },
];
