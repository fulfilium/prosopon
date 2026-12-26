//! The one drawing of a write that has not settled, over keyed rows.
//!
//! A tap takes at once, so a row says nothing while its write is on its way. Only a write that no holder
//! has after ten seconds, or that one refused, speaks, and it speaks where the row's facts are. Writes that wait for the
//! connection are one line for the page, and never a mark on a row. The runtime draws it: it is
//! the root's last child and says it stands at the foot in the `line` layer (`web/src/prosopon/floor.ts`), which places it
//! and ends the page with room for it, so the line covers nothing once the page is scrolled to its end.

use std::collections::BTreeSet;

use crate::Attr::Data;
use crate::node::{Child, Node};
use crate::part_view as view;
use crate::replica::Reach;
use crate::state::{ObjectKey, Written};

/// How long a write may be with no holder before its row says so (ms).
pub const STILL_TRYING_AFTER: u64 = 10_000;
pub const STILL_TRYING: &str = "Not saved yet. Still trying.";
/// Writes wait for the connection, and the device has said that it holds them.
pub const OFFLINE_KEPT: &str =
    "Offline. Your changes are kept on this device and go when the connection is back.";
/// Writes wait for the connection, and only the page holds some of them.
pub const OFFLINE_UNKEPT: &str =
    "Offline. Your changes go when the connection is back. Keep this page open until then.";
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
    /// The mark of a row whose latest unsettled write is `write`, at `now` on the page's clock.
    #[must_use]
    pub fn of(write: Option<&'a Written>, reach: Reach, now: u64) -> Self {
        let Some(Written { at, standing }) = write else {
            return Mark::Quiet;
        };
        match (standing.refused(), reach) {
            (Some(words), _) => Mark::Refused { words },
            (None, Reach::Online)
                if !standing.saved() && now.saturating_sub(*at) > STILL_TRYING_AFTER =>
            {
                Mark::StillTrying
            }
            // Out of reach, the page's line speaks for every row.
            (None, Reach::Online | Reach::Offline) => Mark::Quiet,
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
    view! { Div "line" [view! { P "said" [words] }, acts] }
}

/// What a page says while the store is out of reach: nothing when no write waits, and that the writes are kept only when
/// the device has reported each write that waits.
#[must_use]
pub fn offline<K: Ord>(waiting: &BTreeSet<K>, device: &BTreeSet<K>) -> Option<&'static str> {
    if waiting.is_empty() {
        None
    } else if waiting.is_subset(device) {
        Some(OFFLINE_KEPT)
    } else {
        Some(OFFLINE_UNKEPT)
    }
}

/// The page's line about its writes, which the runtime draws as the last child of the root. `unkept` says why the device
/// cannot keep one of them, and speaks before all else, because the person can lose the write.
pub(crate) fn foot<M>(
    waiting: &BTreeSet<ObjectKey>,
    device: &BTreeSet<ObjectKey>,
    unkept: Option<&str>,
    reach: Reach,
) -> Node<M> {
    let words = unkept.or_else(|| match reach {
        Reach::Online => None,
        Reach::Offline => offline(waiting, device),
    });
    pinned(words.map(|words| view! { P "offline" [words] }))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::{OFFLINE_KEPT, OFFLINE_UNKEPT, offline};

    #[test]
    fn writes_are_called_kept_only_when_the_device_reported_each_of_them() {
        let set = |names: &[u8]| names.iter().copied().collect::<BTreeSet<_>>();
        assert_eq!(offline(&set(&[]), &set(&[1])), None);
        assert_eq!(offline(&set(&[1, 2]), &set(&[1, 2, 3])), Some(OFFLINE_KEPT));
        assert_eq!(offline(&set(&[1, 2]), &set(&[1])), Some(OFFLINE_UNKEPT));
    }
}
