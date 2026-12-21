//! The one drawing of a gap, over keyed rows.
//!
//! A tap takes at once, so a row says nothing while its write is on its way. Only a write that has gone on past
//! ten seconds, or that the store refused, speaks, and it speaks inside the row's own height. A write kept on this
//! device for want of the connection is one line for the page, and never a mark on a row. The line is the page's
//! last child in the flow, held to the bottom of the viewport, so the page has room under its last row as tall as
//! the line and the line covers nothing once the page is scrolled to its end.

use crate::node::Node;
use crate::state::{Gap, KnownPart, Part, Unsettled};
use crate::{Attr, view};

/// How long a write may be on its way before its row says so (ms).
pub const STILL_TRYING_AFTER: u64 = 10_000;
pub const STILL_TRYING: &str = "Not saved yet. Still trying.";
pub const OFFLINE: &str =
    "Offline. Your changes are kept on this device and go when the connection is back.";
/// What a refused row's press says in place of its own.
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

    /// The row's class: `base`, and `refused` when the store refused the write.
    #[must_use]
    pub fn row_class(&self, base: &str) -> String {
        match self {
            Mark::Quiet | Mark::StillTrying => base.to_owned(),
            Mark::Refused { .. } => format!("{base} refused"),
        }
    }

    /// The row's secondary line: `plain` unless the mark speaks in its place. The words of a refusal are clipped to
    /// one line by the stylesheet and whole in the aria label.
    #[must_use]
    pub fn secondary<M>(&self, class: &str, plain: &str) -> Node<M> {
        match self {
            Mark::Quiet => view! { P {Attr::Class => class} [plain] },
            Mark::StillTrying => view! { P {Attr::Class => class} [STILL_TRYING] },
            Mark::Refused { words } => {
                view! { P {Attr::Class => format!("{class} clipped"), Attr::AriaLabel => *words} [*words] }
            }
        }
    }

    /// The row's press: `label` unless the store refused the last write, when it tries again by the same message.
    #[must_use]
    pub fn press<M>(&self, class: &str, label: &str, m: M) -> Node<M> {
        let label = match self {
            Mark::Quiet | Mark::StillTrying => label,
            Mark::Refused { .. } => TRY_AGAIN,
        };
        view! { Button {Attr::Type => "button", Attr::Class => class} @click(m) [label] }
    }
}

/// The page's one line for writes kept on this device, or nothing at all. The page draws it as its last child, and
/// `components.css` holds it to the viewport's bottom inside the flow.
#[must_use]
pub fn offline_line<M, P: Part>(part: &KnownPart<P>) -> Node<M> {
    let line = part
        .kept_here()
        .then(|| ("offline".to_owned(), view! { P "offline" [OFFLINE] }));
    view! { Div "pinned" => line }
}
