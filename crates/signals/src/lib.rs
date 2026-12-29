//! The language of `docs/machine-language.md`, inside Rust: a machine is a function from signals to signals, written with
//! values of Rust that stand for signals, and [`Program::new`] gives it as a table of layers. The readings of a program,
//! such as its run and its text, go over that table.
//!
//! - [`Signal`] and its operators, [`choose`], [`delay`], [`latest`] and [`Sheet::feedback`] write a program.
//! - [`Program::start`] runs it, one tick at a time.
//! - Its `Display` is its text, as equations.
//! - [`Program::restart`] is the program that a truth starts again.

#[cfg(test)]
mod laws;
mod layer;
pub mod numbers;
mod program;
mod run;
mod signal;
mod store;
mod text;

pub use layer::{
    At, Comparison, Cut, Held, Id, Kept, Kind, Layer, Narrow, Number, Numeric, Operation, Term,
    Truth, Wide,
};
pub use program::{ClockName, Face, Faces, Node, On, Program, TwoClocks, Values};
pub use run::Run;
pub use signal::{Cuts, Earlier, Given, Sheet, Signal, choose, delay, latest};
