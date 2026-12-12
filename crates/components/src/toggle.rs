use viewtree::Attr::{self, AriaChecked, AriaPressed, Class, Href, Type};
use viewtree::node::{El, el};
use viewtree::{Node, Tag};

use crate::component::Component;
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

/// What the page says a `Toggle` is to a screen reader: a button that is held down, or a switch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Pressed,
    Switch,
}

impl Role {
    fn mark<M>(self, e: El<M>, state: Switch) -> El<M> {
        match self {
            Role::Pressed => e.set(AriaPressed, state.aria()),
            Role::Switch => e.set(Attr::Role, "switch").set(AriaChecked, state.aria()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Press;

/// What a press decides: the state the page should take.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Became(pub Switch);

/// Switch one thing on or off, as a button. The page holds the state; the part holds nothing.
#[derive(Debug, Clone)]
pub struct Toggle {
    role: Role,
    label: Label,
    state: Switch,
}

impl Toggle {
    #[must_use]
    pub fn new(role: Role, label: impl Into<Label>, state: Switch) -> Self {
        Self {
            role,
            label: label.into(),
            state,
        }
    }
}

impl Component for Toggle {
    type Lent<'a> = &'a Toggle;
    type State = ();
    type Ev = Press;
    type Out = Became;

    fn step((): &mut (), lent: &Toggle, Press: Press) -> Vec<Became> {
        vec![Became(lent.state.flip())]
    }

    fn view((): &(), lent: &Toggle) -> Node<Press> {
        let button = el(Tag::Button).set(Class, "tap toggle").set(Type, "button");
        lent.role
            .mark(button, lent.state)
            .click(Press)
            .child(lent.label.nodes())
            .node()
    }
}

/// Switch one thing on or off, as a place in the address: the link goes to the other state.
#[derive(Debug, Clone)]
pub struct PlacedToggle {
    role: Role,
    label: Label,
    state: Switch,
    to: String,
}

impl PlacedToggle {
    #[must_use]
    pub fn new(role: Role, label: impl Into<Label>, state: Switch, to: impl Into<String>) -> Self {
        Self {
            role,
            label: label.into(),
            state,
            to: to.into(),
        }
    }

    #[must_use]
    pub fn view<M>(&self) -> Node<M> {
        let link = el(Tag::A)
            .set(Class, "tap toggle")
            .set(Href, self.to.as_str());
        let link = match self.role {
            Role::Pressed => link.set(Attr::Role, "button"),
            Role::Switch => link,
        };
        self.role
            .mark(link, self.state)
            .child(self.label.nodes())
            .node()
    }
}
