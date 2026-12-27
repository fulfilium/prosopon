//! A second interpreter of what a page asks for, beside the browser's: whole programs on their devices, a server, the
//! network between them and time, in a plain test on one clock that only a schedule moves.
//!
//! A [`System`] is a value and a [`Move`] is one thing that happens to it. [`System::run`] is a left fold of a list of
//! moves, so two schedules compose by appending, and one schedule gives one run. [`laws`] holds
//! what a test asks of any schedule; one that breaks a law is printed as Rust, to be pasted into a test that uses
//! [`prelude`].
//!
//! An application gives its server and its people as a [`World`]: what a person can do, what the server answers, and what
//! happens at the server by itself. The rest of a schedule, which is the network, the devices, the pages and time, is
//! the same for every application.
//!
//! A program runs here behind the same JSON as in the browser: it is told inputs as text and its effects and listeners
//! are read back. `system.rs` says what each effect and each listener of `prosopon` means, in two total matches, and
//! `system/line.rs` what the line to a holder means, for a page whose state the library keeps ([`viewtree::live`]). A
//! program with both kinds of source says which of its sources is which with [`Listening`].
//!
//! What it leaves out: how long a request, a frame or a write of the device takes other than its place among the other
//! moves, a body cut short (HTTP gives a page the whole body or no answer), a request that is given up because it took
//! too long ([`Move::Lose`] says it), whether a page is shown or hidden, where in its rows the browser keeps a page when
//! a row above comes or goes (a schedule says which rows are in view, [`Move::Look`]), the page's surroundings
//! (`Input::Context`) other than what comes with a frame of a mailbox, a page's store of which the server has the
//! record, a stream's tries before it gives up (the program is told at once), and that the offer to undo goes after a
//! while.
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
    pub use prosopon::Keeping::{Kept, Unkept};
    pub use viewtree::gap::Unkept::{Barred, NoRoom};
}

pub use moves::{Deed, Move, Parcel, schedules};
pub use page::Line;
pub use system::System;
pub use world::{
    Asking, Brought, Frame, Listening, Listens, Mail, Model, MoveOf, Page, Pushed, Reads, Request,
    Served, World,
};
