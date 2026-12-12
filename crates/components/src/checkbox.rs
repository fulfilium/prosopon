use viewtree::Attr::{AriaChecked, Class, Role, Type};
use viewtree::node::el;
use viewtree::{Node, Tag};

use crate::component::Component;
use crate::label::Label;
use crate::toggle::{Became, Press, Switch};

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

/// Tick one thing on or off, as a button with the role of a checkbox. The page holds the state.
#[derive(Debug, Clone)]
pub struct Checkbox {
    label: Label,
    state: Tick,
}

impl Checkbox {
    #[must_use]
    pub fn new(label: impl Into<Label>, state: Tick) -> Self {
        Self {
            label: label.into(),
            state,
        }
    }
}

impl Component for Checkbox {
    type Lent<'a> = &'a Checkbox;
    type State = ();
    type Ev = Press;
    type Out = Became;

    fn step((): &mut (), lent: &Checkbox, Press: Press) -> Vec<Became> {
        vec![Became(lent.state.pressed())]
    }

    fn view((): &(), lent: &Checkbox) -> Node<Press> {
        el(Tag::Button)
            .set(Class, "tap checkbox")
            .set(Type, "button")
            .set(Role, "checkbox")
            .set(AriaChecked, lent.state.aria())
            .click(Press)
            .child(lent.label.nodes())
            .node()
    }
}
