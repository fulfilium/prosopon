use crate::catalogue::Catalogued;
use viewtree::Attr::AriaDisabled;
use viewtree::{Node, view};

use crate::go::Go;
use crate::label::Label;

/// What a press means to the person, for the page's colour to answer: the main act, one that waits beside it, or one
/// that takes something away.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Plain,
    Quiet,
    Destructive,
}

impl Tone {
    /// The classes of a control `base` of this tone.
    pub(crate) fn class(self, base: &str) -> String {
        match self {
            Tone::Plain => format!("tap {base}"),
            Tone::Quiet => format!("tap {base} quiet"),
            Tone::Destructive => format!("tap {base} destructive"),
        }
    }

    /// The `button` of this tone.
    ///
    /// ```
    /// use components::{Go, Tone};
    /// let leave = Tone::Destructive.button("Leave", Go::Act("leave"));
    /// let later = Tone::Quiet.button("Not now", Go::Act("later"));
    /// ```
    #[must_use]
    pub fn button<A: Clone + 'static>(self, label: impl Into<Label>, go: Go<A>) -> Node<A> {
        Go::tap(
            Some(go),
            &self.class("button"),
            label.into().nodes(),
            |e, _| e,
        )
    }
}

/// Do one thing: a press sends the act, or goes to the link. `Tone::button` is one that does not look like the main act.
///
/// ```
/// use components::{Go, button};
/// let save = button("Save", Go::Act("save"));
/// let help = button("Help", Go::<&str>::Link("#/help".into()));
/// ```
#[must_use]
pub fn button<A: Clone + 'static>(label: impl Into<Label>, go: Go<A>) -> Node<A> {
    Tone::Plain.button(label, go)
}

/// A button that cannot be pressed, and says why in words under its label. It has no handler.
///
/// ```
/// use components::button_unavailable;
/// let send = button_unavailable::<&str>("Send", "Write a message first");
/// ```
#[must_use]
pub fn button_unavailable<A: Clone + 'static>(
    label: impl Into<Label>,
    why: impl Into<String>,
) -> Node<A> {
    let mut kids = label.into().nodes();
    kids.push(view! { Span "why" [why.into()] });
    Go::tap(None, &Tone::Plain.class("button"), kids, |e, _| {
        e.set(AriaDisabled, "true")
    })
}

/// The button in each of its states.
#[must_use]
pub(crate) fn catalogue() -> Vec<Catalogued> {
    crate::catalogue::states(
        "button",
        [
            ("available", button("Save", Go::Act(()))),
            ("quiet", Tone::Quiet.button("Not now", Go::Act(()))),
            (
                "destructive",
                Tone::Destructive.button("Leave", Go::Act(())),
            ),
            ("link", button("Open the list", Go::Link("#/list".into()))),
            (
                "unavailable",
                button_unavailable("Send", "Write a message first"),
            ),
        ],
    )
}
