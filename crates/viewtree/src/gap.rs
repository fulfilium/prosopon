//! The one drawing of a gap, over keyed rows.
//!
//! A tap takes at once, so a row says nothing while its write is on its way. Only a write that has gone on past
//! ten seconds, or that the store refused, speaks, and it speaks where the row's facts are. A write kept on this
//! device for want of the connection is one line for the page, and never a mark on a row. The runtime draws it: it is
//! the root's last child and says it stands at the foot in the `line` layer (`web/src/prosopon/floor.ts`), which places it
//! and ends the page with room for it, so the line covers nothing once the page is scrolled to its end.

use crate::Attr::Data;
use crate::kit::para;
use crate::node::Node;
use crate::state::{Gap, Unsettled};
use crate::view;

/// How long a write may be on its way before its row says so (ms).
pub const STILL_TRYING_AFTER: u64 = 10_000;
pub const STILL_TRYING: &str = "Not saved yet. Still trying.";
pub const OFFLINE: &str =
    "Offline. Your changes are kept on this device and go when the connection is back.";
/// The press that asks a refused question again, where asking is all it does.
pub const TRY_AGAIN: &str = "Try again";

/// What a row says of its latest write.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark<'a> {
    Quiet,
    StillTrying,
    Refused { words: &'a str },
}

impl<'a> Mark<'a> {
    /// The mark of a row whose latest unsettled write is `gap`, at `now` on the page's clock.
    #[must_use]
    pub fn of<K>(gap: Option<&'a Unsettled<K>>, now: u64) -> Self {
        match gap {
            // Kept on this device speaks once, in the page's line, and not on the row.
            None
            | Some(Unsettled {
                gap: Gap::KeptHere, ..
            }) => Mark::Quiet,
            Some(Unsettled {
                gap: Gap::Refused { words },
                ..
            }) => Mark::Refused { words },
            Some(Unsettled {
                gap: Gap::Going,
                at,
                ..
            }) => {
                if now.saturating_sub(*at) > STILL_TRYING_AFTER {
                    Mark::StillTrying
                } else {
                    Mark::Quiet
                }
            }
        }
    }
}

/// The one line for writes kept on this device, or nothing at all. The runtime draws it as the last child of the
/// root, a thing of the `line` layer at the foot of the window (`floor.ts`).
pub(crate) fn kept_line<M>(kept_here: bool) -> Node<M> {
    let line = kept_here.then(|| ("offline".to_owned(), para("offline", OFFLINE)));
    view! { Div "pinned" {Data("foot") => "line"} => line }
}
