//! The open todos of one or several stores, in the order of their price under their groups, written against the
//! framework and the library: the address names the stores, the host fetches their objects, the library reads and
//! joins them (`prosopon-store`), and the host typesets the list from the rows `update` hands it.
#![forbid(unsafe_code)]

pub mod model;
pub mod msg;
mod view;
pub mod viewer;

use prosopon::Never;
use prosopon_store::Ask;
use viewtree::{Beside, Handle};

pub use model::{Load, Model, Opening};
pub use msg::{Location, Msg};
pub use viewer::Viewer;

/// The name of each ask of this program: it holds no reading and listens to nothing.
pub type Slot = prosopon::Slot<Never, Ask>;

/// What the host tells this program, as it prints it: each ask a handle, and an answer's body beside it.
pub type Wire = prosopon::Input<Location, Handle, Handle, Handle, Beside>;

#[cfg(target_arch = "wasm32")]
viewtree::export_element!(ViewerPage = viewer::Viewer);
