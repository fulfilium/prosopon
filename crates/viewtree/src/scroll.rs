//! Where a program asks its page's scroll box to go.

use serde::Serialize;
use ts_rs::TS;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "type")]
pub enum Scroll {
    /// The end of the talk that the page shows, which is then kept in view; on another page, the end of the box. A page
    /// with one talk opens at its end and follows it without this, so it needs this only for a press such as "Newest".
    End,
    /// The element marked `data-field` at the top, below the sticky header.
    Top {
        field: String,
    },
    Into {
        field: String,
    },
    /// As far from the end as before this step's patches.
    Keep,
}
