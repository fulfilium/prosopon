use crate::catalogue::Catalogued;
use viewtree::Attr::{AriaCurrent, AriaLabel, AriaSelected, Role};
use viewtree::{Node, view};

use crate::go::Go;
use crate::label::Label;

/// What is chosen. A `Required` choice has its value among the options, so a pick of it changes
/// nothing; a value that no option holds lights none. An `Optional` one can be empty, and the page's act for the
/// chosen option is what empties it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Chosen<T> {
    Required(T),
    Optional(Option<T>),
}

impl<T: PartialEq> Chosen<T> {
    fn lights(&self, value: &T) -> bool {
        match self {
            Chosen::Required(c) | Chosen::Optional(Some(c)) => c == value,
            Chosen::Optional(None) => false,
        }
    }

    /// Whether a pick of `value` changes nothing.
    fn keeps(&self, value: &T) -> bool {
        matches!(self, Chosen::Required(c) if c == value)
    }
}

/// Pick one of a few, each option a button, or a link when `go` gives one. The chosen option of a `Required` choice
/// that is a button has no handler, since a pick of it changes nothing; the chosen one of an `Optional` choice sends
/// the act `go` gives for it, which the page makes the one that clears it.
///
/// ```
/// use components::{Chosen, Go, choice};
/// let size = choice(
///     "Size",
///     &Chosen::Required("m"),
///     [("s", "Small".into()), ("m", "Medium".into())],
///     |size| Go::Act(*size),
/// );
/// ```
#[must_use]
pub fn choice<T: PartialEq, A: Clone + 'static>(
    said: &str,
    chosen: &Chosen<T>,
    options: impl IntoIterator<Item = (T, Label)>,
    go: impl Fn(&T) -> Go<A>,
) -> Node<A> {
    let mut links = true;
    let options: Vec<Node<A>> = options
        .into_iter()
        .map(|(value, label)| {
            let on = chosen.lights(&value);
            let go = go(&value);
            let link = matches!(go, Go::Link(_));
            links &= link;
            let go = (link || !chosen.keeps(&value)).then_some(go);
            Go::tap(go, "tap", label.nodes(), |e, _| {
                if link {
                    e.set(AriaCurrent, on.then_some("true"))
                } else {
                    e.set(Role, "option")
                        .set(AriaSelected, if on { "true" } else { "false" })
                }
            })
        })
        .collect();
    let role = if links { "group" } else { "listbox" };
    view! { Div "choice" {Role => role, AriaLabel => said} [options] }
}

/// The choice, required and optional, with a value chosen and with none, and as links.
#[must_use]
pub(crate) fn catalogue() -> Vec<Catalogued> {
    let options = || {
        ["Day", "Week", "Month"]
            .into_iter()
            .map(|words| (words, Label::from(words)))
    };
    let act = |_: &&str| Go::Act(());
    let link = |words: &&str| Go::Link(format!("#/{words}"));
    crate::catalogue::states(
        "choice",
        [
            (
                "required",
                choice("Range", &Chosen::Required("Week"), options(), act),
            ),
            (
                "optional, one chosen",
                choice("Range", &Chosen::Optional(Some("Week")), options(), act),
            ),
            (
                "optional, none chosen",
                choice("Range", &Chosen::Optional(None), options(), act),
            ),
            (
                "links",
                choice("Range", &Chosen::Required("Week"), options(), link),
            ),
        ],
    )
}
