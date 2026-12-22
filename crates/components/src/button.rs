use crate::catalogue::Catalogued;
use viewtree::Attr::AriaDisabled;
use viewtree::{Node, view};

use crate::go::Go;
use crate::label::Label;

/// Do one thing: a press sends the act, or goes to the link.
///
/// ```
/// use components::{Go, button};
/// let save = button("Save", Go::Act("save"));
/// let help = button("Help", Go::<&str>::Link("#/help".into()));
/// ```
#[must_use]
pub fn button<A: Clone + 'static>(label: impl Into<Label>, go: Go<A>) -> Node<A> {
    Go::tap(Some(go), "tap button", label.into().nodes(), |e, _| e)
}

/// A button that cannot be pressed, and says why in words a screen reader reads. It has no handler.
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
    Go::tap(None, "tap button", kids, |e, _| e.set(AriaDisabled, "true"))
}

/// The button in each of its states.
#[must_use]
pub(crate) fn catalogue() -> Vec<Catalogued> {
    crate::catalogue::states(
        "button",
        [
            ("available", button("Save", Go::Act(()))),
            ("link", button("Open the list", Go::Link("#/list".into()))),
            (
                "unavailable",
                button_unavailable("Send", "Write a message first"),
            ),
        ],
    )
}
