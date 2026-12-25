use std::collections::BTreeSet;

use serde::Serialize;
use ts_rs::TS;
use viewtree::Subs;

use crate::never::Never;
use crate::slot::Slot;

/// What a page listens to; equal sources are one listener. `L` names the readings the host keeps
/// of its own, `K` the keys it hands a page and `W` what a stream comes from; the application declares them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "type")]
pub enum Sub<L, K, W = String> {
    /// `Input::Held` whenever the GET of `path` moves.
    Hold {
        path: String,
    },
    Watch {
        local: L,
    },
    /// `Input::Heard` for each frame, `Opened` and `Lost`. The page makes the address of `from`, so a value of the
    /// application's own, a secret in a field of it, need never be written as a path.
    Stream {
        from: W,
    },
    /// `Input::Changed` whenever this device keeps more or less, by this tab or another, from what it held when the page
    /// opened. A page that adds what came and takes away what is gone holds what the device holds.
    Device,
    /// `Input::Heard` with a `Keyed` for each key pressed.
    Keys {
        keys: BTreeSet<K>,
    },
    /// `Input::Answered` once at `instant`, epoch ms.
    At {
        #[ts(type = "number")]
        instant: i64,
    },
    /// `Input::Answered` at every animation frame.
    Frames,
}

/// The sources of a page at one model.
pub type Listening<H, A, L, K, S = Never, W = String> = Subs<Slot<H, A, S>, Sub<L, K, W>>;

/// A source and the slot it is named by; each constructor pairs the slot case its source makes.
pub type Listens<H, A, L, K, S = Never, W = String> = (Slot<H, A, S>, Sub<L, K, W>);

#[must_use]
pub fn hold<H, A, L, K, S, W>(ask: H, path: String) -> Listens<H, A, L, K, S, W> {
    (Slot::Held(ask), Sub::Hold { path })
}

#[must_use]
pub fn watch<H, A, L, K, S, W>(ask: H, local: L) -> Listens<H, A, L, K, S, W> {
    (Slot::Held(ask), Sub::Watch { local })
}

#[must_use]
pub fn stream<H, A, L, K, S, W>(ask: S, from: W) -> Listens<H, A, L, K, S, W> {
    (Slot::Streamed(ask), Sub::Stream { from })
}

#[must_use]
pub fn device<H, A, L, K, S, W>(ask: S) -> Listens<H, A, L, K, S, W> {
    (Slot::Streamed(ask), Sub::Device)
}

#[must_use]
pub fn keys<H, A, L, K, S, W>(ask: S, keys: BTreeSet<K>) -> Listens<H, A, L, K, S, W> {
    (Slot::Streamed(ask), Sub::Keys { keys })
}

#[must_use]
pub fn at<H, A, L, K, S, W>(ask: A, instant: i64) -> Listens<H, A, L, K, S, W> {
    (Slot::Asked(ask), Sub::At { instant })
}

#[must_use]
pub fn frames<H, A, L, K, S, W>(ask: A) -> Listens<H, A, L, K, S, W> {
    (Slot::Asked(ask), Sub::Frames)
}
