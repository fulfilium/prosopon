use crate::catalogue::Catalogued;
use partnames::Attr::{AriaChecked, Class, Role, Type};
use partnames::node::el;
use partnames::{Node, Tag};

use crate::label::Label;
use crate::toggle::Switch;

/// What a checkbox shows. `Mixed` is shown only when the page says so, for a parent whose children differ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tick {
    Off,
    On,
    Mixed,
}

impl From<Switch> for Tick {
    fn from(s: Switch) -> Self {
        match s {
            Switch::Off => Tick::Off,
            Switch::On => Tick::On,
        }
    }
}

impl Tick {
    /// What a press makes it: a mixed box is first made whole.
    #[must_use]
    pub fn pressed(self) -> Switch {
        match self {
            Tick::Off | Tick::Mixed => Switch::On,
            Tick::On => Switch::Off,
        }
    }

    fn aria(self) -> &'static str {
        match self {
            Tick::Off => Switch::Off.aria(),
            Tick::On => Switch::On.aria(),
            Tick::Mixed => "mixed",
        }
    }
}

/// Tick one thing on or off. It is a button with the role of a checkbox. The page holds `state`; a press sends `act`,
/// which the page makes from `state.pressed()`.
///
/// ```
/// use components::{Tick, checkbox};
/// let done = checkbox("Done", Tick::On, "untick");
/// ```
#[must_use]
pub fn checkbox<A: Clone + 'static>(label: impl Into<Label>, state: Tick, act: A) -> Node<A> {
    el(Tag::Button)
        .set(Class, "tap checkbox")
        .set(Type, "button")
        .set(Role, "checkbox")
        .set(AriaChecked, state.aria())
        .click(act)
        .child(label.into().nodes())
        .node()
}

/// The checkbox in each of its states.
#[must_use]
pub(crate) fn catalogue() -> Vec<Catalogued> {
    crate::catalogue::states(
        "checkbox",
        [
            ("off", checkbox("Everything", Tick::Off, ())),
            ("on", checkbox("Everything", Tick::On, ())),
            ("mixed", checkbox("Everything", Tick::Mixed, ())),
        ],
    )
}
