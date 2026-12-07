use std::collections::BTreeSet;

use serde::{Serialize, Serializer};
use viewtree::Kinded;

use crate::model::View;
use crate::msg::Msg;

/// A key the deck listens to. The host reports a press by the name `KeyboardEvent.key` gives it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Key {
    Right,
    Space,
    PageDown,
    Left,
    PageUp,
    P,
}

impl Key {
    pub const ALL: [Key; 6] = [
        Key::Right,
        Key::Space,
        Key::PageDown,
        Key::Left,
        Key::PageUp,
        Key::P,
    ];

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Key::Right => "ArrowRight",
            Key::Space => " ",
            Key::PageDown => "PageDown",
            Key::Left => "ArrowLeft",
            Key::PageUp => "PageUp",
            Key::P => "p",
        }
    }

    #[must_use]
    pub fn read(frame: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|key| key.name() == frame)
    }

    /// What the key does while `shown` is on screen.
    #[must_use]
    pub fn means(self, shown: View) -> Msg {
        match self {
            Key::Right | Key::Space | Key::PageDown => Msg::Next,
            Key::Left | Key::PageUp => Msg::Back,
            Key::P => Msg::Show(shown.other()),
        }
    }

    #[must_use]
    pub fn all() -> BTreeSet<Key> {
        Self::ALL.into_iter().collect()
    }
}

impl Serialize for Key {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_str(self.name())
    }
}

/// The source of the keys while `View` is shown. The slot differs between the views so that a
/// key's frame says which view it was pressed in, and `p` can leave it without asking the model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Pressing(pub View);

impl Kinded for Pressing {
    fn kind(&self) -> &'static str {
        "Pressing"
    }
}
