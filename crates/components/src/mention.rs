use partnames::Attr::{Class, Href};
use partnames::node::el;
use partnames::{Node, Tag, view};

use crate::catalogue::Catalogued;
use crate::senses::seen_only;

/// Where a mention leads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Leads {
    /// The `href` of what it mentions.
    To(String),
    /// Nowhere on this page: what is mentioned is read and not pressed.
    Nowhere,
}

/// A link with what is behind it
///
/// The words have ↗ and a line of their own under them, so that nobody presses to find out. It is one link to a screen
/// reader. With nowhere to lead, or where the host has taken the `href` away, it has no arrow and takes no press.
///
/// ```
/// use components::{Leads, mention};
/// mention::<()>("The mail", Leads::Nowhere, "Ada");
/// ```
#[must_use]
pub fn mention<M: 'static>(
    words: impl Into<String>,
    leads: Leads,
    behind: impl Into<String>,
) -> Node<M> {
    let mut link = el(Tag::A).set(Class, "mention tap");
    if let Leads::To(to) = leads {
        link = link.set(Href, to.as_str());
    }
    let arrow = seen_only(el(Tag::Span).set(Class, "mention-arrow").child(" \u{2197}"));
    link.child(vec![
        view! { Span "mention-words" [words.into(), arrow] },
        view! { Span "mention-behind" [behind.into()] },
    ])
    .node()
}

/// One that leads, and one with nowhere to go.
#[must_use]
pub(crate) fn catalogue() -> Vec<Catalogued> {
    let one = |leads| {
        mention(
            "The letter it came from",
            leads,
            "Ada Lovelace: Winter times",
        )
    };
    crate::catalogue::states(
        "mention",
        [
            ("leads to it", one(Leads::To("#/letters/1".into()))),
            ("leads nowhere", one(Leads::Nowhere)),
        ],
    )
}
