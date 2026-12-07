//! A slide deck you present from, written against the framework and nothing else: the model is
//! the deck and the place in it, next and back are steps, and the address holds the place.
#![forbid(unsafe_code)]

pub mod address;
pub mod deck;
pub mod keys;
pub mod model;
pub mod msg;

use prosopon::Never;

pub use address::{Address, Number};
pub use deck::{Deck, Part, Place, Slide, Upcoming};
pub use keys::{Key, Pressing};
pub use model::{Model, View};
pub use msg::Msg;

/// What `update` asks the host to do: the framework's effects, with no ask, no POST body and
/// none of this program's own.
pub type Effect = prosopon::Effect<Never, Never, Never>;
