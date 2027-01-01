use crate::catalogue::Catalogued;
use partnames::Attr::{self, AriaChecked, AriaPressed};
use partnames::Node;
use partnames::node::El;

use crate::go::Go;
use crate::label::Label;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Switch {
    Off,
    On,
}

impl From<bool> for Switch {
    fn from(on: bool) -> Self {
        if on { Switch::On } else { Switch::Off }
    }
}

impl Switch {
    #[must_use]
    pub fn flip(self) -> Self {
        match self {
            Switch::Off => Switch::On,
            Switch::On => Switch::Off,
        }
    }

    pub(crate) fn aria(self) -> &'static str {
        match self {
            Switch::Off => "false",
            Switch::On => "true",
        }
    }
}

/// How a toggle is heard.
///
/// A screen reader hears a button that is held down, or a switch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Pressed,
    Switch,
}

impl Role {
    fn mark<M>(self, e: El<M>, state: Switch, link: bool) -> El<M> {
        match self {
            Role::Pressed if link => e.set(Attr::Role, "button").set(AriaPressed, state.aria()),
            Role::Pressed => e.set(AriaPressed, state.aria()),
            Role::Switch => e.set(Attr::Role, "switch").set(AriaChecked, state.aria()),
        }
    }
}

/// Switch one thing on or off. The page holds `state`, and `go` is what a press does: an act that sends the other
/// state, or a link to it.
///
/// ```
/// use components::{Go, Role, Switch, toggle};
/// let wifi = toggle(Role::Switch, "Wifi", Switch::On, Go::Act("wifi off"));
/// ```
#[must_use]
pub fn toggle<A: Clone + 'static>(
    role: Role,
    label: impl Into<Label>,
    state: Switch,
    go: Go<A>,
) -> Node<A> {
    Go::tap(Some(go), "tap toggle", label.into().nodes(), |e, go| {
        role.mark(e, state, matches!(go, Some(Go::Link(_))))
    })
}

/// The toggle in each role and each state.
#[must_use]
pub(crate) fn catalogue() -> Vec<Catalogued> {
    let go = || Go::Act(());
    crate::catalogue::states(
        "toggle",
        [
            (
                "pressed, off",
                toggle(Role::Pressed, "Mute", Switch::Off, go()),
            ),
            (
                "pressed, on",
                toggle(Role::Pressed, "Mute", Switch::On, go()),
            ),
            (
                "switch, off",
                toggle(Role::Switch, "Wi-Fi", Switch::Off, go()),
            ),
            (
                "switch, on",
                toggle(Role::Switch, "Wi-Fi", Switch::On, go()),
            ),
        ],
    )
}
