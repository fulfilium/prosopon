use viewtree::Attr::{Class, Role, Type};
use viewtree::node::{el, slot};
use viewtree::{Node, Tag};

use crate::component::Component;
use crate::disclosure::{Fold, Header};
use crate::inset::Inset;
use crate::label::Label;
use crate::layers::Opener;
use crate::sheet::{self, Sheet};
use scene::Share;

/// How an action looks and sounds: a destructive one is named so by its class, for the page's colour to answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Plain,
    Destructive,
}

impl Tone {
    fn class(self) -> &'static str {
        match self {
            Tone::Plain => "tap action",
            Tone::Destructive => "tap action destructive",
        }
    }
}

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

    fn get(&self, index: usize) -> Option<&Action<T>> {
        self.all().nth(index)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ev {
    /// The `index`th action, counted from the first.
    Pick(usize),
    Dismiss,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Out<T> {
    Chose(T),
    Became(Fold),
    Focus(Opener),
}

impl<T> From<sheet::Out> for Out<T> {
    fn from(out: sheet::Out) -> Self {
        match out {
            sheet::Out::Became(fold) => Out::Became(fold),
            sheet::Out::Focus(opener) => Out::Focus(opener),
        }
    }
}

/// A sheet over a menu of one to five actions. Choosing one tells the page which, and shuts the sheet; a dismissal shuts
/// it and tells nothing of the actions.
#[derive(Debug, Clone)]
pub struct ActionSheet<T> {
    sheet: Sheet,
    actions: Actions<T>,
}

impl<T> ActionSheet<T> {
    #[must_use]
    pub fn new(
        header: impl Into<Header>,
        fold: Fold,
        body_id: impl Into<String>,
        shown: Share,
        inset: Inset,
        opener: Opener,
        actions: Actions<T>,
    ) -> Self {
        Self {
            sheet: Sheet::new(header, fold, body_id, shown, inset, opener),
            actions,
        }
    }

    /// The sheet, for the page's regions and its motion.
    #[must_use]
    pub fn sheet(&self) -> &Sheet {
        &self.sheet
    }
}

impl<T: Clone + 'static> Component for ActionSheet<T> {
    type Lent<'a> = &'a ActionSheet<T>;
    type State = ();
    type Ev = Ev;
    type Out = Out<T>;

    fn step((): &mut (), lent: &ActionSheet<T>, ev: Ev) -> Vec<Out<T>> {
        let shut: Vec<Out<T>> = Sheet::step(&mut (), &lent.sheet, sheet::Ev::Dismiss)
            .into_iter()
            .map(Out::from)
            .collect();
        match ev {
            Ev::Dismiss => shut,
            // A sheet that is already shut has nothing to shut and chooses nothing.
            Ev::Pick(index) => lent
                .actions
                .get(index)
                .filter(|_| !shut.is_empty())
                .map_or_else(Vec::new, |action| {
                    std::iter::once(Out::Chose(action.value.clone()))
                        .chain(shut)
                        .collect()
                }),
        }
    }

    fn view((): &(), lent: &ActionSheet<T>) -> Node<Ev> {
        slot(lent.sheet.drawn(Ev::Dismiss, || {
            let items: Vec<Node<Ev>> = lent
                .actions
                .all()
                .enumerate()
                .map(|(index, action)| {
                    el(Tag::Button)
                        .set(Class, action.tone.class())
                        .set(Type, "button")
                        .set(Role, "menuitem")
                        .click(Ev::Pick(index))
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
}
