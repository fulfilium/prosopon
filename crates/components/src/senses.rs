//! A word has a place where it is seen and a place where it is heard, and the two may differ: a drawing shows a word
//! that a line of news says. Words in the usual place are both, and need no part. These are the parts that are one of
//! the two, so a page has each word once for the eye and once for a screen reader.

use partnames::Attr::{Inert, Role};
use partnames::node::{El, Never};
use partnames::{Node, view};

use crate::catalogue::Catalogued;

/// A picture: what `el` draws is seen, and nothing else. No screen reader hears it, no key reaches it and no press
/// lands on it; a press there lands on what is around it, so a button's picture is still the button.
///
/// ```
/// use components::seen_only;
/// use viewtree::{Tag, node::el};
/// let picture = seen_only::<()>(el(Tag::Span).child("Pelican"));
/// ```
#[must_use]
pub fn seen_only<M: 'static>(el: El<Never>) -> Node<M> {
    el.set(Inert, true).node().map(|never| match never {})
}

/// Words that are only heard, where they stand.
///
/// ```
/// use components::heard_only;
/// let name = heard_only::<()>("Ada");
/// ```
#[must_use]
pub fn heard_only<M>(words: impl Into<String>) -> Node<M> {
    view! { Span "unseen" [words.into()] }
}

/// Words that are only heard, and are news: a screen reader says them when they change. The part stays on the page
/// and its words change, so it is drawn also while there is nothing to say.
///
/// ```
/// use components::heard_news;
/// let news = heard_news::<()>("Pelican");
/// ```
#[must_use]
pub fn heard_news<M>(words: impl Into<String>) -> Node<M> {
    view! { Span "unseen" {Role => "status"} [words.into()] }
}

/// A word in a picture, said as news.
pub(crate) fn catalogue() -> Vec<Catalogued> {
    let word = "Pelican";
    crate::catalogue::states(
        "senses",
        [(
            "a picture of a word that is heard as news",
            view! { Div "" [
                seen_only(partnames::node::el(partnames::Tag::Span).child(word)),
                heard_news(word),
            ] },
        )],
    )
}
