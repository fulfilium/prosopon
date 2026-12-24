use crate::catalogue::Catalogued;
use viewtree::Attr::{Class, Role, Type};
use viewtree::node::{el, slot};
use viewtree::{Node, Tag};

use crate::button::Tone;
use crate::label::Label;
use crate::sheet::Sheet;

/// One thing a sheet offers: its words, its tone, and the caller's value, which the page is told when it is chosen.
#[derive(Debug, Clone)]
pub struct Action<T> {
    pub label: Label,
    pub tone: Tone,
    pub value: T,
}

impl<T> Action<T> {
    #[must_use]
    pub fn new(label: impl Into<Label>, tone: Tone, value: T) -> Self {
        Self {
            label: label.into(),
            tone,
            value,
        }
    }
}

/// The most actions a sheet offers.
pub const MOST: usize = 5;

/// More actions than a sheet offers, and how many were given.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TooMany(pub usize);

/// One to five actions: the first is held apart so that none is not a value.
#[derive(Debug, Clone)]
pub struct Actions<T> {
    first: Action<T>,
    rest: Vec<Action<T>>,
}

impl<T> Actions<T> {
    pub fn new(first: Action<T>, rest: Vec<Action<T>>) -> Result<Self, TooMany> {
        if rest.len() < MOST {
            Ok(Self { first, rest })
        } else {
            Err(TooMany(rest.len() + 1))
        }
    }

    fn all(&self) -> impl Iterator<Item = &Action<T>> {
        std::iter::once(&self.first).chain(&self.rest)
    }
}

/// A sheet over a menu of one to five actions. A press on an action sends `pick` of its value, and a dismissal or a
/// press on the header sends `dismiss`; the page shuts the sheet with `Sheet::step`.
///
/// ```
/// use components::{Action, Actions, Fold, Inset, LayerId, Opener, Sheet, Share, Tone, action_sheet};
/// let sheet = Sheet::new(LayerId("actions"), "Ada's list", Fold::Open, "actions-body", Share::FULL, Inset::NONE, Opener::Page);
/// let actions = Actions::new(
///     Action::new("Rename", Tone::Plain, "rename"),
///     vec![Action::new("Delete", Tone::Destructive, "delete")],
/// )
/// .unwrap();
/// let menu = action_sheet(&sheet, &actions, |act| *act, "dismiss");
/// ```
#[must_use]
pub fn action_sheet<T, A: Clone + 'static>(
    sheet: &Sheet,
    actions: &Actions<T>,
    pick: impl Fn(&T) -> A,
    dismiss: A,
) -> Node<A> {
    slot(sheet.drawn(dismiss, || {
        let items: Vec<Node<A>> = actions
            .all()
            .map(|action| {
                el(Tag::Button)
                    .set(Class, action.tone.class("action"))
                    .set(Type, "button")
                    .set(Role, "menuitem")
                    .click(pick(&action.value))
                    .child(action.label.nodes())
                    .node()
            })
            .collect();
        vec![
            el(Tag::Div)
                .set(Class, "actions")
                .set(Role, "menu")
                .child(items)
                .node(),
        ]
    }))
}

/// The sheet of actions, open: shut, it draws nothing.
#[must_use]
pub(crate) fn catalogue() -> Vec<Catalogued> {
    let sheet = Sheet::new(
        crate::layers::LayerId("actions"),
        "Ada's list",
        crate::disclosure::Fold::Open,
        "actions-body",
        scene::Share::FULL,
        crate::inset::Inset::NONE,
        crate::layers::Opener::Page,
    );
    let actions = Actions::new(
        Action::new("Rename", Tone::Plain, ()),
        vec![
            Action::new("Keep it", Tone::Quiet, ()),
            Action::new("Delete", Tone::Destructive, ()),
        ],
    )
    .expect("three actions are within the most a sheet offers");
    crate::catalogue::states(
        "action_sheet",
        [(
            "open, plain, quiet and destructive",
            action_sheet(&sheet, &actions, |()| (), ()),
        )],
    )
}
