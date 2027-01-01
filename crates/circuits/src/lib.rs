//! The language of `docs/circuit-language.md`, inside Rust: a circuit is a function from signals to signals, written with
//! values of Rust that stand for signals, and [`Circuit::new`] gives it as a table of layers. The readings of a circuit,
//! such as its run and its text, go over that table.
//!
//! The core knows how a circuit is wired. What its wires carry, and the operations on that, come from a [`Set`].
//!
//! - [`choose`], [`delay`], [`latest`], [`Sheet::feedback`] and [`Signal::each`] wire a circuit, whatever its set.
//! - [`Spans`] says which place of one signal each place of another belongs to, when each has several of its own.
//! - [`numbers`] is the set of the circuits for sound, with the operators.
//! - [`kinds!`] lists the kinds of another set. [`Signal::with`] and its neighbours write the operations of any set.
//! - [`define`] makes the body of a function a definition of the circuit, and each use of the function a call.
//!   [`Sheet::call`] calls a circuit that is there already, and [`Sheet::call_each`] calls it at each of many places.
//! - [`Circuit::written_out`] is the circuit with the equations of each definition in the place of its calls.
//!   [`Circuit::replace`] is the change that puts another definition in the place of one.
//! - [`Circuit::opened`] is the circuit that also gives out each named value inside its calls.
//! - [`Circuit::start`] runs a circuit, one tick at a time.
//! - [`Circuit::compile`] gives a WebAssembly module that plays it, a block of ticks at a time.
//! - Its `Display` is its text, as equations.
//! - Its [`Definition`] is it without the types of its ports, with its names, its calls and the equations of each.
//! - [`Circuit::restart`] is the circuit that a truth starts again.
//! - [`Definition::delay`] is the delay from one layer to another, and [`Circuit::work`] counts the operations of a tick.
//! - [`Circuit::becomes`] is a [`Change`] to another circuit, which a run or a module makes between two ticks.
//! - [`Circuit::same`] is which layers of a changed circuit are still the same.

mod change;
mod circuit;
#[cfg(test)]
mod laws;
mod layer;
pub mod numbers;
mod readings;
mod rewrite;
mod run;
mod set;
mod signal;
mod spans;
mod store;
mod text;
pub mod wasm;

pub use change::Change;
pub use circuit::{Call, Circuit, ClockName, Definition, Face, Faces, Node, On, Single, Values};
pub use layer::{All, At, Id, To};
pub use readings::{Counted, Counts, Same};
pub use rewrite::{Inside, TwoClocks};
pub use run::{Does, Here, Run, Runs};
pub use set::{Kind, Operation, Set};
pub use signal::{Cuts, Earlier, Given, Sheet, Signal, Signals, choose, define, delay, latest};
pub use spans::Spans;
pub use text::{Close, Constant, Parts, Piece, Writes, Written};

/// What [`kinds!`] writes names of.
#[doc(hidden)]
pub mod parts {
    pub use clocked::Clock;

    pub use crate::layer::{Layer, Shape};
    pub use crate::set::{Answers, Ask, Member};
    pub use crate::signal::Source;
    pub use crate::store::Store;
}
