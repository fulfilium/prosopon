//! The one drawing of a gap, over keyed rows.
//!
//! A tap takes at once, so a row says nothing while its write is on its way. Only a write that has gone on past
//! ten seconds, or that the store refused, speaks, and it speaks where the row's facts are. A write kept on this
//! device for want of the connection is one line for the page, and never a mark on a row. The runtime draws it: it is
//! the root's last child and says it stands at the foot in the `line` layer (`web/src/prosopon/floor.ts`), which places it
//! and ends the page with room for it, so the line covers nothing once the page is scrolled to its end.

use crate::Attr::Data;
use crate::kit::para;
use crate::node::{Child, Node};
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

/// A [`Mark`] that owns its words, so that a row drawn later can hold it.
#[derive(Hash)]
pub(crate) enum Held {
    Quiet,
    StillTrying,
    Refused { words: String },
}

impl Held {
    pub(crate) fn mark(&self) -> Mark<'_> {
        match self {
            Held::Quiet => Mark::Quiet,
            Held::StillTrying => Mark::StillTrying,
            Held::Refused { words } => Mark::Refused { words },
        }
    }
}

impl From<Mark<'_>> for Held {
    fn from(mark: Mark<'_>) -> Self {
        match mark {
            Mark::Quiet => Held::Quiet,
            Mark::StillTrying => Held::StillTrying,
            Mark::Refused { words } => Held::Refused {
                words: words.to_owned(),
            },
        }
    }
}

/// The lines that stand at the foot of the window, over the end of the page: a thing of the `line` layer (`floor.ts`).
/// With no line in it, it is not drawn.
#[must_use]
pub fn pinned<M>(lines: impl Child<M>) -> Node<M> {
    view! { Div "pinned" {Data("foot") => "line"} [lines] }
}

/// One line at the foot: what there is to say, and after it the things to do about it.
#[must_use]
pub fn line<M>(words: &str, acts: impl IntoIterator<Item = Node<M>>) -> Node<M> {
    let acts: Vec<Node<M>> = acts.into_iter().collect();
    view! { Div "line" [para("said", words), acts] }
}

/// The one line for writes kept on this device, or nothing at all. The runtime draws it as the last child of the root.
pub(crate) fn kept_line<M>(kept_here: bool) -> Node<M> {
    pinned(kept_here.then(|| para("offline", OFFLINE)))
}
