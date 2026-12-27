//! A balancing toy that shows clocks, late readings and replay. A pole stands on a cart, the cart moves to keep it up, and
//! a finger pushes it. What keeps it up are four parts on four clocks, joined by links that are late and lose things.
//!
//! `docs/balancingpole.md` says what each piece means. [`world`] is the pole and the cart. [`reading`] is a value with its
//! time, and what one clock knows of another. [`belief`] is the fold of the readings.

pub mod belief;
pub mod parts;
pub mod reading;
pub mod world;

#[cfg(test)]
mod laws;
