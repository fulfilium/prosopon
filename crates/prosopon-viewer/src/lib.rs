//! The open todos of one or several stores, in the order of their price under their groups, written against the
//! framework and the library: the address names the stores, the host fetches their objects, the library reads and
//! joins them, and the host typesets the list from the rows `update` hands it.
#![forbid(unsafe_code)]

pub mod address;
pub mod ask;
pub mod bounds;
pub mod fetch;
pub mod list;
pub mod model;
pub mod msg;
pub mod names;
mod read;
mod view;
pub mod viewer;

use prosopon::Never;
use viewtree::{Beside, Handle};

pub use address::{Address, Refused};
pub use ask::Ask;
pub use list::{Listing, Row};
pub use model::{Load, Model, Opening};
pub use msg::{Location, Msg};
pub use viewer::Viewer;

/// What `update` asks the host to do: the framework's effects, with the rows as the body of the one POST
/// and none of this program's own.
pub type Effect = prosopon::Effect<Ask, Vec<Row>, Never>;

/// The name of each ask of this program: it holds no reading and listens to nothing.
pub type Slot = prosopon::Slot<Never, Ask>;

/// What the host tells this program, as it prints it: each ask a handle, and an answer's body beside it.
pub type Wire = prosopon::Input<Location, Handle, Handle, Handle, Beside>;

#[cfg(target_arch = "wasm32")]
viewtree::export_element!(ViewerPage = viewer::Viewer);
