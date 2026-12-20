/// A question this program asks the host and takes the answer of later.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Ask {
    /// The Typst the host holds for the count `count`, as HTML.
    Typeset { count: i64 },
    /// The clock: a new line of the feed, and a second more on the page's own time, every [`crate::model::TICK`] ms.
    Tick,
    /// The store's answer to the objects sent it: what it holds now, or why no answer came.
    Send,
    /// A press's own timer, due at once: the write it made goes to the store when this is answered, not from the press.
    Flush,
}

viewtree::kinded!(Ask: Typeset, Tick, Send, Flush);

/// A stream this program listens to.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stream {
    /// The store of tasks: what it holds as the stream opens, and again whenever it takes or refuses an object.
    Store,
}

viewtree::kinded!(Stream: Store);

impl Ask {
    /// The block this ask fills. The key names the count, so an answer that comes late fills
    /// the block of its own count and never overwrites a newer one.
    #[must_use]
    pub fn key(count: i64) -> String {
        format!("count/{count}")
    }
}
