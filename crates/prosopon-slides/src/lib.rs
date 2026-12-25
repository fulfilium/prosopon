//! A slide deck you present from, written against the framework and nothing else: the deck is a
//! Typst document the host typesets, one page a slide; the model is its count of pages, their
//! notes and the place in it, next and back are steps, and the address holds the place.
#![forbid(unsafe_code)]

pub mod address;
pub mod ask;
pub mod contract;
pub mod deck;
pub mod hearing;
pub mod keys;
pub mod model;
pub mod msg;
mod show;
pub mod slides;

use prosopon::Never;
use viewtree::{Beside, Handle};

pub use address::{Address, Located, Name, Number, Sharing};
pub use ask::{Ask, Own, Pages};
pub use deck::{Deck, Note, Place, Upcoming};
pub use hearing::Hearing;
pub use keys::Key;
pub use model::{At, Model, View};
pub use msg::Msg;
pub use slides::Slides;

/// What `update` asks the host to do: the framework's effects, with the place as the body of a
/// POST, and the one of its own.
pub type Effect = prosopon::Effect<Ask, Number, Own<Ask>>;

/// The name of each ask and source of this program: its pages, its writes of the place, the keys
/// of the view that is shown and the store's place.
pub type Slot = prosopon::Slot<Never, Ask, Hearing>;

/// What the host tells this program, as it prints it: each source a handle.
pub type Wire = prosopon::Input<Never, Handle, Handle, Handle, Beside>;

#[cfg(target_arch = "wasm32")]
viewtree::export_element!(SlidesPage = slides::Slides);
