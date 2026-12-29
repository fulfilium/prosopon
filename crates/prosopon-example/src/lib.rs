//! A program written against the framework and nothing else: a counter, a feed a clock adds to, a list of rows with a
//! field each, the count typeset by the host, and tasks kept in a store. It is a page: its state names the parts and
//! where each lives, `act` is a pure update of them, and `view` is a pure function of what the page knows. The runtime
//! owns the tasks' replica and sends their writes. Beside it stand eight smaller pages: About, which only reads, Lines,
//! which keeps its place in the address, Dial, which draws a picture of its own, Films, which shows two films, Talk,
//! which keeps a message and posts it in one step, Answers, whose messages hold more than words, Desk, whose answers are
//! signed on the device and judged, and Tally, which reads the store of the tasks beside this page.
#![forbid(unsafe_code)]

pub mod about;
pub mod added;
pub mod answers;
pub mod ask;
pub mod desk;
pub mod dial;
pub mod films;
pub mod lines;
pub mod office;
pub mod page;
pub mod row;
pub mod talk;
pub mod tally;
pub mod task;
pub mod tasks;

use prosopon::Never;
use viewtree::page::Paged;
use viewtree::reads::Reads;
use viewtree::{Beside, Handle};

pub use ask::Ask;
pub use page::{Act, Example, Flags};
pub use row::{Row, RowId, Rows};

/// What the page asks of the host: the framework's effects, with no body to post and none of its own.
pub type Effect = prosopon::Effect<Ask, Never, Never>;

/// What the host tells this program, as it prints it: each ask a handle, and an answer's body beside it.
pub type Wire = prosopon::Input<Never, Handle, Handle, Handle, Beside>;

/// The page under its runtime, as the host drives it.
pub type ExampleProgram = Paged<Example>;

/// The About page under its runtime.
pub type AboutProgram = Reads<about::About, about::Chrome>;

#[cfg(target_arch = "wasm32")]
viewtree::export_element!(ExamplePage = ExampleProgram);
#[cfg(target_arch = "wasm32")]
viewtree::export_element!(AboutPage = AboutProgram);
#[cfg(target_arch = "wasm32")]
viewtree::export_element!(LinesPage = lines::Lines);
#[cfg(target_arch = "wasm32")]
viewtree::export_element!(DialPage = dial::Dial);
#[cfg(target_arch = "wasm32")]
viewtree::export_element!(FilmsPage = films::Films);
#[cfg(target_arch = "wasm32")]
viewtree::export_element!(TalkPage = talk::Talk);
#[cfg(target_arch = "wasm32")]
viewtree::export_element!(AnswersPage = answers::Answers);
#[cfg(target_arch = "wasm32")]
viewtree::export_element!(DeskPage = Paged<desk::Answering>);
#[cfg(target_arch = "wasm32")]
viewtree::export_element!(TallyPage = Paged<tally::Tally>);
#[cfg(target_arch = "wasm32")]
viewtree::export_element!(ExampleThread = prosopon_store::keeper::Keeper<Example>);
