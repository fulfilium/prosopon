use std::collections::BTreeSet;

use crate::catalogue::Catalogued;
use partnames::Attr::{AriaCurrent, AriaLabel, AriaSelected, Class, Role};
use partnames::{Node, view};

use crate::go::Go;
use crate::label::Label;
use crate::toggle::{Role as Held, Switch, toggle};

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

/// Pick one of a few. Each option is a button, or a link when `go` gives one. The chosen option of a `Required` choice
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
    one_of("choice", said, chosen, options, go)
}

/// A [`choice`] whose options are sentences: they stand under each other.
///
/// ```
/// use components::{Chosen, Go, choice_of_lines};
/// let who = choice_of_lines(
///     "Who reads it",
///     &Chosen::Required(0),
///     [(0, "Only you".into()), (1, "Everyone who has the link to this recipe".into())],
///     |who| Go::Act(*who),
/// );
/// ```
#[must_use]
pub fn choice_of_lines<T: PartialEq, A: Clone + 'static>(
    said: &str,
    chosen: &Chosen<T>,
    options: impl IntoIterator<Item = (T, Label)>,
    go: impl Fn(&T) -> Go<A>,
) -> Node<A> {
    one_of("choice lines", said, chosen, options, go)
}

fn one_of<T: PartialEq, A: Clone + 'static>(
    class: &'static str,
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
    named(class, role, said, options)
}

/// Options under one name, which a screen reader says for the set.
fn named<A>(class: &'static str, role: &'static str, said: &str, options: Vec<Node<A>>) -> Node<A> {
    view! { Div {Class => class, Role => role, AriaLabel => said} [options] }
}

/// Light any number of a few. Each option is a [`toggle`], pressed when `lit` holds it. `go` is given the option
/// pressed, not the set it would leave, so two presses before the next draw both count.
///
/// ```
/// use components::{Go, chips};
/// use std::collections::BTreeSet;
/// let days = chips(
///     "Days",
///     &BTreeSet::from(["mon"]),
///     [("mon", "Monday".into()), ("tue", "Tuesday".into())],
///     |day| Go::Act(*day),
/// );
/// ```
#[must_use]
pub fn chips<T: Ord, A: Clone + 'static>(
    said: &str,
    lit: &BTreeSet<T>,
    options: impl IntoIterator<Item = (T, Label)>,
    go: impl Fn(&T) -> Go<A>,
) -> Node<A> {
    let options = options
        .into_iter()
        .map(|(value, label)| {
            let state = Switch::from(lit.contains(&value));
            toggle(Held::Pressed, label, state, go(&value))
        })
        .collect();
    named("chips", "group", said, options)
}

/// The choice, required and optional, with a value chosen and with none, and as links; the chips with none, some
/// and all lit, and more than one line holds.
#[must_use]
pub(crate) fn catalogue() -> Vec<Catalogued> {
    let options = || {
        ["Day", "Week", "Month"]
            .into_iter()
            .map(|words| (words, Label::from(words)))
    };
    let act = |_: &&str| Go::Act(());
    let link = |words: &&str| Go::Link(format!("#/{words}"));
    let mut states = crate::catalogue::states(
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
            (
                "sentences",
                choice_of_lines(
                    "Who reads it",
                    &Chosen::Required("Only you"),
                    [
                        "Only you",
                        "The people of this kitchen",
                        "Everyone who has the link, also without an account of their own",
                    ]
                    .into_iter()
                    .map(|words| (words, Label::from(words))),
                    act,
                ),
            ),
        ],
    );
    let meals = ["Breakfast", "Lunch", "Dinner"];
    let many = [
        "Breakfast",
        "Lunch",
        "Dinner",
        "Dessert",
        "Vegetarian",
        "Quick",
        "Freezes well",
    ];
    let lit = |of: &[&'static str], lit: &[&'static str]| {
        let options = of.iter().map(|&words| (words, Label::from(words)));
        chips("Tags", &lit.iter().copied().collect(), options, act)
    };
    states.extend(crate::catalogue::states(
        "chips",
        [
            ("none lit", lit(&meals, &[])),
            ("some lit", lit(&meals, &["Dinner"])),
            ("all lit", lit(&meals, &meals)),
            ("more than a line holds", lit(&many, &["Dinner", "Quick"])),
        ],
    ));
    states
}
