//! A program written against the framework and nothing else: a counter, a feed a clock adds to, a list of rows with a
//! field each, the count typeset by the host, and the tasks of a shared store. One model, one `update`, a `view` of the model,
//! and every effect a value `update` returns.
#![forbid(unsafe_code)]

pub mod ask;
pub mod example;
pub mod model;
pub mod msg;
pub mod office;
pub mod row;
pub mod task;

use prosopon::{Never, Nothing};
use viewtree::{Beside, Handle};

pub use ask::{Ask, Stream};
pub use example::Example;
pub use model::Model;
pub use msg::Msg;
pub use prosopon_store::shelf::Reach;
pub use row::{Row, RowId};
pub use task::{Frame, Sent};

/// What `update` asks the host to do: the framework's effects, with the objects the store has not taken as the body
/// of the one POST and none of this program's own.
pub type Effect = prosopon::Effect<Ask, Sent, Never>;

/// The name of each source and ask of this program: it holds no reading, and listens to the store's stream.
pub type Slot = prosopon::Slot<Never, Ask, Stream>;

/// What the host tells this program, as it prints it: each ask a handle, and an answer's body beside it.
pub type Wire = prosopon::Input<Nothing, Handle, Handle, Handle, Beside>;

#[cfg(target_arch = "wasm32")]
viewtree::export_element!(ExamplePage = example::Example);
