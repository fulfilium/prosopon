//! The one drawing of a gap, over keyed rows.
//!
//! A tap takes at once, so a row says nothing while its write is on its way. Only a write that has gone on past
//! ten seconds, or that the store refused, speaks, and it speaks inside the row's own height. A write kept on this
//! device for want of the connection is one line for the page, and never a mark on a row. The line is the page's
//! last child in the flow, held to the bottom of the viewport, so the page has room under its last row as tall as
//! the line and the line covers nothing once the page is scrolled to its end.

use crate::kit::{button, para};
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

/// The classes of a row's three parts.
const TITLE: &str = "title";
const STATE: &str = "state";
const PRESS: &str = "press";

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

/// A row as its part says it, with no gap in sight: a title, where the row stands, and the press that changes it.
/// [`Row::draw`] is the one place a [`Mark`] changes how a row looks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row<'a, M> {
    /// The row's class, which gains `refused` when the store refused its write.
    pub class: &'a str,
    pub title: &'a str,
    /// Where the row stands, in words.
    pub state: &'a str,
    /// What the press says, and the act it makes.
    pub press: (&'a str, M),
}

impl<M> Row<'_, M> {
    /// The row under `mark`: its own words while quiet, "still trying" in the standing's place when a write has gone
    /// on past ten seconds, and the store's words (clipped to one line by the stylesheet, whole in the aria label)
    /// when it refused, with the press trying again by the same act.
    #[must_use]
    pub fn draw(self, mark: Mark<'_>) -> Node<M> {
        let (label, act) = self.press;
        let (class, state, label) = match mark {
            Mark::Quiet => (self.class.to_owned(), para(STATE, self.state), label),
            Mark::StillTrying => (self.class.to_owned(), para(STATE, STILL_TRYING), label),
            Mark::Refused { words } => (
                format!("{} refused", self.class),
                view! { P {Attr::Class => format!("{STATE} clipped"), Attr::AriaLabel => words} [words] },
                TRY_AGAIN,
            ),
        };
        let parts = [
            ("title".to_owned(), para(TITLE, self.title)),
            ("state".to_owned(), state),
            ("press".to_owned(), button(PRESS, label, act)),
        ];
        view! { Li {Attr::Class => class} => parts }
    }
}

/// The page's one line for writes kept on this device, or nothing at all. The page draws it as its last child, and
/// `components.css` holds it to the viewport's bottom inside the flow.
#[must_use]
pub fn offline_line<M, P: Part>(part: &KnownPart<P>) -> Node<M> {
    let line = part
        .kept_here()
        .then(|| ("offline".to_owned(), para("offline", OFFLINE)));
    view! { Div "pinned" => line }
}
