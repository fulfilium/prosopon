//! A Prodrome store read in a page, with no page of its own: the address names the stores, the host fetches their
//! objects, and the library reads and joins them into the rows of the open todos. A program that lists or prices a
//! store takes this crate and not the viewer application, which carries the exports of its own browser module.
#![forbid(unsafe_code)]

pub mod address;
pub mod alongside;
pub mod ask;
pub mod bounds;
pub mod covers;
pub mod fetch;
pub mod keeper;
pub mod list;
pub mod names;
pub mod note;
pub mod objects;
pub mod office;
pub mod people;
pub mod proof;
mod read;
pub mod records;
pub mod run;
pub mod server;
pub mod shelf;
pub mod tells;
pub mod thread;
mod waits;

use prosopon::Never;

pub use address::{Address, Refused};
pub use alongside::Alongside;
pub use ask::Ask;
pub use list::{Listing, Row};

/// What a program asks the host to do while it reads a store: the framework's effects, with the rows as the body of
/// the one POST and none of the program's own.
pub type Effect = prosopon::Effect<Ask, Vec<Row>, Never>;
