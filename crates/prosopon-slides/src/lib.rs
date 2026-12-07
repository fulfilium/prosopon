//! A slide deck you present from, written against the framework and nothing else: the model is
//! the deck and the place in it, next and back are steps, and the address holds the place.
#![forbid(unsafe_code)]

pub mod address;
pub mod deck;
pub mod keys;
pub mod model;
pub mod msg;
pub mod sample;
mod show;
pub mod slides;

use prosopon::Never;
use viewtree::{Beside, Handle};

pub use address::{Address, Number};
pub use deck::{Deck, Part, Place, Slide, Upcoming};
pub use keys::{Key, Pressing};
pub use model::{Model, View};
pub use msg::Msg;
pub use slides::Slides;

/// What `update` asks the host to do: the framework's effects, with no ask, no POST body and
/// none of this program's own.
pub type Effect = prosopon::Effect<Never, Never, Never>;

/// The name of each source of this program: the keys of the view that is shown.
pub type Slot = prosopon::Slot<Never, Never, Pressing>;

/// What the host tells this program, as it prints it: each source a handle.
pub type Wire = prosopon::Input<Address, Handle, Handle, Handle, Beside>;

#[cfg(target_arch = "wasm32")]
viewtree::export_element!(SlidesPage = slides::Slides);
