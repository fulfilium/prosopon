//! The clocks of the parts.

use clocked::{Clock, Periodic};

/// Two hundred times a second.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Angle;
impl Clock for Angle {}
impl Periodic for Angle {
    const RATE: u32 = 200;
}

/// Thirty times a second.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Picture;
impl Clock for Picture {}
impl Periodic for Picture {
    const RATE: u32 = 30;
}

/// A thousand times a second.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Push;
impl Clock for Push {}
impl Periodic for Push {
    const RATE: u32 = 1000;
}
