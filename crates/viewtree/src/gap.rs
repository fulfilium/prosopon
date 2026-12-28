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
use crate::replica::Network;
use crate::state::Written;

/// How long a write may be with no holder before its row says so (ms).
pub const STILL_TRYING_AFTER: u64 = 10_000;
pub const STILL_TRYING: &str = "Not saved yet. Still trying.";
/// Writes wait for the connection, and the device has said that it holds them.
pub const OFFLINE_KEPT: &str =
    "Offline. Your changes are kept on this device and go when the connection is back.";
/// Writes wait for the connection, and only the page holds some of them.
pub const OFFLINE_UNKEPT: &str =
    "Offline. Your changes go when the connection is back. Keep this page open until then.";
/// The device answered with what does not read as things of the page's store.
pub const UNREAD: &str =
    "This device kept something that this page cannot read, so it may be missing here.";
/// The press that asks a refused question again, where asking is all it does.
pub const TRY_AGAIN: &str = "Try again";

/// Why this device took nothing of what it was to keep.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(
    feature = "host",
    derive(prodrome_json::FromJson, serde::Serialize, ts_rs::TS)
)]
pub enum Unkept {
    /// The device has no room for it.
    NoRoom,
    /// The browser does not let the page do it.
    Barred,
}

impl Unkept {
    /// What a page says of a write that the device did not take.
    #[must_use]
    pub const fn words(self) -> &'static str {
        match self {
            Self::NoRoom => "Not kept: this device has no room left.",
            Self::Barred => "Not kept: this browser does not let the page keep anything.",
        }
    }
}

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
    pub fn of(write: Option<&'a Written>, network: Network, now: u64) -> Self {
        let Some(Written { at, standing, .. }) = write else {
            return Mark::Quiet;
        };
        match (standing.refused(), network) {
            (Some(words), _) => Mark::Refused { words },
            (None, Network::Online)
                if !standing.saved() && now.saturating_sub(*at) > STILL_TRYING_AFTER =>
            {
                Mark::StillTrying
            }
            // Out of reach, the page's line speaks for every row.
            (None, Network::Online | Network::Offline) => Mark::Quiet,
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
