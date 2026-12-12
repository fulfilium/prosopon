use viewtree::Attr::{AriaDisabled, Class, Type};
use viewtree::node::el;
use viewtree::{Node, Tag, view};

use crate::component::Component;
use crate::gesture::DRIVEN;
use crate::label::Label;
use crate::toggle::Press;

/// Whether a press does anything now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Availability {
    Ready,
    /// Something this button started is not done.
    Pending,
    /// It cannot be pressed, and why, in words a screen reader says.
    Unavailable(String),
}

/// What a press decides: that the page should do what the button is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pressed;

/// Do one thing. The press comes from the gesture (`gesture::Recogniser`) that drives the node, not from a click, so a
/// scroll that starts on it or a finger that leaves it presses nothing.
#[derive(Debug, Clone)]
pub struct Button {
    label: Label,
    availability: Availability,
}

impl Button {
    #[must_use]
    pub fn new(label: impl Into<Label>, availability: Availability) -> Self {
        Self {
            label: label.into(),
            availability,
        }
    }
}

impl Component for Button {
    type Lent<'a> = &'a Button;
    type State = ();
    type Ev = Press;
    type Out = Pressed;

    fn step((): &mut (), lent: &Button, Press: Press) -> Vec<Pressed> {
        match lent.availability {
            Availability::Ready => vec![Pressed],
            Availability::Pending | Availability::Unavailable(_) => vec![],
        }
    }

    fn view((): &(), lent: &Button) -> Node<Press> {
        let (disabled, why) = match &lent.availability {
            Availability::Ready => (None, None),
            Availability::Pending => (Some("true"), None),
            Availability::Unavailable(words) => (Some("true"), Some(words.as_str())),
        };
        let mut nodes = lent.label.nodes();
        nodes.extend(why.map(|words| view! { Span "why" [words] }));
        el(Tag::Button)
            .set(Class, "tap button")
            .set(Type, "button")
            .set(DRIVEN, true)
            .set(AriaDisabled, disabled)
            .child(nodes)
            .node()
    }
}
