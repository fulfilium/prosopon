//! A second interpreter of what a page asks for, beside the browser's: whole programs on their devices, a server, the
//! network between them and time, in a plain test on one clock that only a schedule moves.
//!
//! A [`System`] is a value and a [`Move`] is one thing that happens to it. [`System::run`] is a left fold of a list of
//! moves, so two schedules compose by appending, and one schedule gives one run. [`laws`] says what holds of every
//! schedule; a schedule that breaks a law is printed as Rust, to be pasted into a test that uses
//! [`prelude`].
//!
//! An application gives its server and its people as a [`World`]: what a person can do, what the server answers, and what
//! happens at the server by itself. The rest of a schedule, which is the network, the devices, the pages and time, is
//! the same for every application.
//!
//! A program runs here behind the same JSON as in the browser: it is told inputs as text and its effects and listeners
//! are read back. `system.rs` says what each effect and each listener means, in two total matches.
//!
//! What it leaves out: how long a request or a frame takes other than its place among the other moves, how long a device
//! takes to keep something (it answers in the same move), a body cut short (HTTP gives a page the whole body or no
//! answer), whether a page is shown or hidden, the page's surroundings (`Input::Context`), and a stream's tries before it
//! gives up (it is told `Lost` when the connection is cut).
#![forbid(unsafe_code)]

pub mod laws;
mod moves;
mod page;
mod store;
mod system;
mod world;

/// The names a printed schedule is written with.
pub mod prelude {
    pub use crate::{Move::*, Parcel::*};
    pub use prosopon::Keeping::{Barred, Kept, NoRoom};
}

pub use moves::{Deed, Move, Parcel, schedules};
pub use page::Line;
pub use system::System;
pub use world::{
    Asking, Frame, Listening, Model, MoveOf, Page, Pushed, Reads, Request, Served, World,
};
