//! A program written against the framework and nothing else: a counter, a feed a clock adds to, a list of rows with a
//! field each, the count typeset by the host, and tasks kept in a store. It is a page: its state names the parts and
//! where each lives, `act` is a pure update of them, and `view` is a pure function of what the page knows. The runtime
//! owns the tasks' replica and sends their writes.
#![forbid(unsafe_code)]

pub mod ask;
pub mod office;
pub mod page;
pub mod row;
pub mod task;
pub mod tasks;

use prosopon::{Never, Nothing};
use viewtree::page::Paged;
use viewtree::{Beside, Handle};

pub use ask::Ask;
pub use page::{Act, Example, Flags};
pub use row::{Row, RowId};

/// What the page asks of the host: the framework's effects, with no body to post and none of its own.
pub type Effect = prosopon::Effect<Ask, Never, Never>;

/// The name of each ask of this program: it holds no reading and listens to nothing of its own.
pub type Slot = prosopon::Slot<Never, Ask, Never>;

/// What the host tells this program, as it prints it: each ask a handle, and an answer's body beside it.
pub type Wire = prosopon::Input<Nothing, Handle, Handle, Handle, Beside>;

/// The page under its runtime, as the host drives it.
pub type ExampleProgram = Paged<Example>;

#[cfg(target_arch = "wasm32")]
viewtree::export_element!(ExamplePage = ExampleProgram);
