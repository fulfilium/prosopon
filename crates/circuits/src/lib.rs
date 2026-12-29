//! The language of `docs/circuit-language.md`, inside Rust: a circuit is a function from signals to signals, written with
//! values of Rust that stand for signals, and [`Circuit::new`] gives it as a table of layers. The readings of a circuit,
//! such as its run and its text, go over that table.
//!
//! - [`Signal`] and its operators, [`choose`], [`delay`], [`latest`] and [`Sheet::feedback`] write a circuit.
//! - [`Circuit::start`] runs it, one tick at a time.
//! - Its `Display` is its text, as equations.
//! - [`Circuit::restart`] is the circuit that a truth starts again.
//! - [`Circuit::delay`] is the delay from one layer to another, and [`Circuit::work`] counts the operations of a tick.
//! - [`Circuit::same`] is which layers of a changed circuit are still the same.

mod circuit;
#[cfg(test)]
mod laws;
mod layer;
pub mod numbers;
mod readings;
mod run;
mod signal;
mod store;
mod text;

pub use circuit::{Circuit, ClockName, Face, Faces, Node, On, TwoClocks, Values};
pub use layer::{
    At, Comparison, Cut, Held, Id, Kept, Kind, Layer, Narrow, Number, Numeric, Operation, Term,
    Truth, Wide,
};
pub use run::Run;
pub use signal::{Cuts, Earlier, Given, Sheet, Signal, choose, delay, latest};
