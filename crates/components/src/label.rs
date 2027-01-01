use crate::catalogue::Catalogued;
use partnames::Attr::{AriaLabel, Class};
use partnames::node::el;
use partnames::node::{El, Never};
use partnames::{Node, Tag, view};
use prodrome_json::FromJson;
use serde::{Deserialize, Serialize};

/// What an option says: words, and perhaps a count that a screen reader names in words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Label {
    words: String,
    count: Option<Count>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, FromJson)]
pub struct Count {
    pub shown: String,
    pub said: String,
}

impl Count {
    pub(crate) fn node<M>(&self) -> Node<M> {
        view! { Span "count" {AriaLabel => self.said.as_str()} [self.shown.as_str()] }
    }
}

impl Label {
    #[must_use]
    pub fn counted(words: impl Into<String>, count: Count) -> Self {
        Self {
            words: words.into(),
            count: Some(count),
        }
    }

    pub(crate) fn words(&self) -> &str {
        &self.words
    }

    pub(crate) fn nodes<M>(&self) -> Vec<Node<M>> {
        let mut nodes = vec![partnames::node::text(self.words.as_str())];
        nodes.extend(self.count.as_ref().map(Count::node));
        nodes
    }
}

impl<S: Into<String>> From<S> for Label {
    fn from(words: S) -> Self {
        Self {
            words: words.into(),
            count: None,
        }
    }
}

/// What a control shows
///
/// Words are named by what they say. Drawn nodes are named by `name`, which a screen reader says in their place: a chart,
/// an icon, a typeset title, a symbol such as a "…" named "More", or a whole picture that is pressed. They sit inside the
/// control, so they hold no handler that can fire.
#[derive(Debug, Clone)]
pub enum Shows {
    Words(Label),
    Drawn {
        name: String,
        nodes: Vec<Node<Never>>,
    },
}

impl Shows {
    #[must_use]
    pub fn drawn(name: impl Into<String>, nodes: Vec<Node<Never>>) -> Self {
        Shows::Drawn {
            name: name.into(),
            nodes,
        }
    }

    pub(crate) fn nodes<M: 'static>(&self) -> Vec<Node<M>> {
        match self {
            Shows::Words(label) => label.nodes(),
            Shows::Drawn { nodes, .. } => nodes
                .iter()
                .map(|node| node.clone().map(|never| match never {}))
                .collect(),
        }
    }

    /// The classes of a control `base` that shows this.
    pub(crate) fn class(&self, base: &str) -> String {
        match self {
            Shows::Words(_) => base.to_owned(),
            Shows::Drawn { .. } => format!("{base} drawn"),
        }
    }

    /// `control` with the name that a screen reader says in place of a drawing, and then `after`; words are their own
    /// name, and what follows them in the control is heard after them.
    pub(crate) fn named<M>(&self, control: El<M>, after: Option<&str>) -> El<M> {
        match (self, after) {
            (Shows::Words(_), _) => control.set(AriaLabel, None::<&str>),
            (Shows::Drawn { name, .. }, None) => control.set(AriaLabel, name.as_str()),
            (Shows::Drawn { name, .. }, Some(after)) => {
                control.set(AriaLabel, format!("{name} {after}"))
            }
        }
    }
}

impl<L: Into<Label>> From<L> for Shows {
    fn from(label: L) -> Self {
        Shows::Words(label.into())
    }
}

/// Words that name something and take no touch.
///
/// ```
/// use components::label;
/// let words = label::<()>("Two cups of flour");
/// ```
#[must_use]
pub fn label<A>(words: impl Into<Label>) -> Node<A> {
    el(Tag::Span)
        .set(Class, "label")
        .child(words.into().nodes())
        .node()
}

/// The label in each of its states.
#[must_use]
pub(crate) fn catalogue() -> Vec<Catalogued> {
    crate::catalogue::states(
        "label",
        [
            ("words", label("Ada's kitchen")),
            (
                "counted",
                label(Label::counted(
                    "Unread",
                    Count {
                        shown: "3".into(),
                        said: "3 unread".into(),
                    },
                )),
            ),
        ],
    )
}
