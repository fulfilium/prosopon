//! A program written against the framework and nothing else: a counter, a feed a clock adds to, a list of rows with a
//! field each, and the count typeset by the host. One model, one `update`, a `view` of the model,
//! and every effect a value `update` returns.
#![forbid(unsafe_code)]

pub mod ask;
pub mod example;
pub mod model;
pub mod msg;
pub mod row;
pub mod task;

use prosopon::{Never, Nothing};
use viewtree::{Beside, Handle};

pub use ask::{Ask, Stream};
pub use example::Example;
pub use model::Model;
pub use msg::Msg;
pub use row::{Row, RowId};
pub use task::{ActId, Task, TaskId};

/// What `update` asks the host to do: the framework's effects, with the number of an act as the POST body and none of
/// this program's own.
pub type Effect = prosopon::Effect<Ask, Act, Never>;

/// The body of a request for an act: its number, which the box sends back with how the act ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct Act {
    pub act: ActId,
}

/// The name of each source and ask of this program: it holds no reading, and listens to the tasks stream.
pub type Slot = prosopon::Slot<Never, Ask, Stream>;

/// What the host tells this program, as it prints it: each ask a handle, and an answer's body beside it.
pub type Wire = prosopon::Input<Nothing, Handle, Handle, Handle, Beside>;

#[cfg(target_arch = "wasm32")]
viewtree::export_element!(ExamplePage = example::Example);
