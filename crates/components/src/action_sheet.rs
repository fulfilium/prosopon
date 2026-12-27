use crate::catalogue::Catalogued;
use partnames::Attr::{AriaDescribedby, Class, Id, Role, Type};
use partnames::node::{el, slot};
use partnames::{Node, Tag, view};

use crate::button::Tone;
use crate::inset::Inset;
use crate::label::Label;
use crate::sheet::{Edge, Sheet};

/// One thing a sheet offers. It has its words, its tone, and the caller's value, which the page is told when chosen.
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

/// What a question over a sheet says under itself, and the words of the answer that changes nothing.
#[derive(Debug, Clone)]
struct Asked {
    words: String,
    keep: Label,
}

/// One to five actions: the first is held apart so that none is not a value.
#[derive(Debug, Clone)]
pub struct Actions<T> {
    asked: Option<Asked>,
    first: Action<T>,
    rest: Vec<Action<T>>,
}

impl<T> Actions<T> {
    pub fn new(first: Action<T>, rest: Vec<Action<T>>) -> Result<Self, TooMany> {
        if rest.len() < MOST {
            Ok(Self {
                asked: None,
                first,
                rest,
            })
        } else {
            Err(TooMany(rest.len() + 1))
        }
    }

    /// These actions as the answers to a question, which the sheet's header asks: `words` say what follows from them, and
    /// `keep` is the answer that changes nothing. It sends the sheet's `dismiss` and stands last, at the foot of the
    /// screen, where the press that asked often was, so the same press made twice changes nothing.
    ///
    /// ```
    /// use components::{Action, Actions, Tone};
    /// let delete = Action::new("Delete", Tone::Destructive, "delete");
    /// let asked = Actions::new(delete, Vec::new()).unwrap().asked("This cannot be undone.", "Keep it");
    /// ```
    #[must_use]
    pub fn asked(self, words: impl Into<String>, keep: impl Into<Label>) -> Self {
        Self {
            asked: Some(Asked {
                words: words.into(),
                keep: keep.into(),
            }),
            ..self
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
/// use components::{Action, Actions, Edge, Fold, Inset, LayerId, Opener, Sheet, Tone, action_sheet};
/// let foot = Edge::Foot(Inset::NONE);
/// let sheet = Sheet::new(LayerId("actions"), "Ada's list", Fold::Open, "actions-body", foot, Opener::Page);
/// let actions = Actions::new(
///     Action::new("Rename", Tone::Quiet, "rename"),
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
    slot(sheet.drawn(dismiss.clone(), || {
        let item = |label: &Label, tone: Tone, act: A| {
            el(Tag::Button)
                .set(Class, tone.class("action"))
                .set(Type, "button")
                .set(Role, "menuitem")
                .click(act)
                .child(label.nodes())
                .node()
        };
        let asked = actions.asked.as_ref();
        let items: Vec<Node<A>> = actions
            .all()
            .map(|action| item(&action.label, action.tone, pick(&action.value)))
            .chain(asked.map(|asked| item(&asked.keep, Tone::Quiet, dismiss)))
            .collect();
        let told = format!("{}-told", sheet.body_id());
        let words = asked.map(|asked| {
            el(Tag::P)
                .set(Class, "actions-told")
                .set(Id, told.as_str())
                .child(asked.words.as_str())
                .node()
        });
        let menu = el(Tag::Div)
            .set(Class, "actions")
            .set(Role, "menu")
            .set(AriaDescribedby, words.as_ref().map(|_| told.as_str()))
            .child(items)
            .node();
        view! { Div "" [words, menu] }
    }))
}

/// The sheet of actions at each edge, open: shut, it draws nothing.
#[must_use]
pub(crate) fn catalogue() -> Vec<Catalogued> {
    let delete = || Action::new("Delete", Tone::Destructive, ());
    let menu = |body_id, edge| {
        let actions = Actions::new(Action::new("Rename", Tone::Quiet, ()), vec![delete()])
            .expect("two actions are within the most a sheet offers");
        let sheet = Sheet::open(body_id, "Ada's list", edge);
        action_sheet(&sheet, &actions, |()| (), ())
    };
    let question = |body_id, edge| {
        let asked = Actions::new(delete(), Vec::new())
            .expect("one action is within the most a sheet offers")
            .asked("It goes for everyone who shares it.", "Keep it");
        let sheet = Sheet::open(body_id, "Delete this list?", edge);
        action_sheet(&sheet, &asked, |()| (), ())
    };
    let foot = Edge::Foot(Inset::NONE);
    crate::catalogue::states(
        "action_sheet",
        [
            ("open, quiet and destructive", menu("actions-body", foot)),
            (
                "open, a question and what follows",
                question("asked-body", foot),
            ),
            (
                "open at the head, quiet and destructive",
                menu("actions-head-body", Edge::Head),
            ),
            (
                "open at the head, a question and what follows",
                question("asked-head-body", Edge::Head),
            ),
        ],
    )
}
