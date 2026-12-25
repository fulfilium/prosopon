use crate::catalogue::Catalogued;
use partnames::Attr::{AriaLabel, Class};
use partnames::node::el;
use partnames::{Node, Tag, view};

/// What an option says: words, and perhaps a count that a screen reader names in words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Label {
    words: String,
    count: Option<Count>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Count {
    pub shown: String,
    pub said: String,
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
        if let Some(c) = &self.count {
            nodes.push(view! { Span "count" {AriaLabel => c.said.as_str()} [c.shown.as_str()] });
        }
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
