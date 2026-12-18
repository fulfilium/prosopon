use crate::task::{ActId, TaskId};

/// A question this program asks the host and takes the answer of later.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Ask {
    /// The Typst the host holds for the count `count`, as HTML.
    Typeset { count: i64 },
    /// The clock: a reading of the feed, a new line, every [`TICK`] ms.
    Tick,
    /// The box's word on the request of the person's act `act` on `task`: taken in, or refused outright. How the act
    /// ends comes on the tasks stream.
    Act { act: ActId, task: TaskId },
}

viewtree::kinded!(Ask: Typeset, Tick, Act);

/// A stream this program listens to.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stream {
    /// The tasks: the whole list as it opens, and again whenever the box moves one.
    Tasks,
}

viewtree::kinded!(Stream: Tasks);

impl Ask {
    /// The block this ask fills. The key names the count, so an answer that comes late fills
    /// the block of its own count and never overwrites a newer one.
    #[must_use]
    pub fn key(count: i64) -> String {
        format!("count/{count}")
    }
}
