//! The line at the bottom: what can be done with what is in focus, in one place with its keys.

use partnames::Attr::{AriaLabel, Class, Role};
use partnames::node::{Never, el, text};
use partnames::{Node, Tag, view};

use crate::catalogue::Catalogued;
use crate::offers::{Can, Keyboard, Keys, Offers, Verb};

/// What is in focus, and what is over it.
#[derive(Debug, Clone, Copy)]
pub struct Here<'a> {
    pub above: Above<'a>,
    /// The place of the thing in its list, and how many the list has: "1 of 7".
    pub of: Option<(u32, u32)>,
    pub name: &'a str,
}

/// Where [`Verb::UP`] leads.
#[derive(Debug, Clone, Copy)]
pub enum Above<'a> {
    /// Nowhere: nothing is over what is in focus, and no Home comes over it. A page then offers no [`Verb::UP`].
    Nothing,
    /// To Home.
    Home,
    /// To the page with this name.
    Page(&'a str),
}

/// The verbs that have a place of their own in the line; every other action of the page stands between the name and
/// [`Verb::TAKE_OUT`].
const PLACED: [Verb; 7] = [
    Verb::UP,
    Verb::PREVIOUS,
    Verb::NEXT,
    Verb::TAKE_OUT,
    Verb::FILL,
    Verb::SHOW_BESIDE,
    Verb::HELP,
];

/// Always there, each row as high as its tallest action: `‹`, ↑, ↓, the place in the list, the name, the actions of the
/// page, Take out and Fill. Each is there while the page offers it. The name and the place have what room the actions
/// leave. Actions that do not fit one row go to a second over it.
///
/// The arrows keep their width when they cannot be used, and their row stays at the foot, so a finger that presses ↓
/// again finds ↓.
///
/// ```
/// use components::{Above, Can, Here, Keyboard, Verb, bottom_line, offers};
///
/// let keys = Keyboard::default().over(offers![Verb::UP => Can::now(())], |_| ());
/// let here = Here { above: Above::Page("Errands"), of: Some((1, 7)), name: "Book the ferry" };
/// let line = bottom_line(&keys, here);
/// ```
#[must_use]
pub fn bottom_line<M: Clone + 'static>(keys: &Keys<M>, here: Here<'_>) -> Node<M> {
    let up = match here.above {
        Above::Nothing => keys.keyed(Verb::UP),
        Above::Home => keys.faced(
            Verb::UP,
            "Home".into(),
            face("bottom-home", "\u{2039} Home"),
        ),
        Above::Page(name) => keys.faced(
            Verb::UP,
            format!("Up to {name}"),
            face("bottom-back", &format!("\u{2039} {name}")),
        ),
    };
    let arrow =
        |verb, name: &str, glyph| keys.faced(verb, name.into(), face("bottom-arrow", glyph));
    let of = here
        .of
        .map(|(nth, of)| view! { Span "bottom-of" [format!("{nth} of {of}")] });
    let own: Vec<Node<M>> = keys
        .verbs()
        .filter(|verb| !PLACED.contains(verb))
        .filter_map(|verb| keys.keyed(verb))
        .collect();
    let fill = |verb: Verb| keys.faced(verb, verb.says().into(), face("bottom-fill", verb.says()));
    let last = keys
        .keyed(Verb::TAKE_OUT)
        .into_iter()
        .chain([Verb::FILL, Verb::SHOW_BESIDE].into_iter().filter_map(fill));
    el(Tag::Div)
        .set(Class, "bottom")
        .set(Role, "group")
        .set(AriaLabel, "What you can do here")
        .child(view! { Div "bottom-row" [
            up,
            arrow(Verb::PREVIOUS, "Previous", "\u{2191}"),
            arrow(Verb::NEXT, "Next", "\u{2193}"),
            view! { Div "bottom-words" [of, view! { Span "bottom-name" [text(here.name)] }] },
            own,
            last.collect::<Vec<_>>(),
        ] })
        .child(keys.said())
        .node()
}

fn face(class: &str, words: &str) -> Vec<Node<Never>> {
    vec![view! { Span {Class => class} [words] }]
}

/// A line in a list, at an end of it, at a root with Home, and alone.
#[must_use]
pub(crate) fn catalogue() -> Vec<Catalogued> {
    const DONE: Verb = Verb::new("Done", &[partnames::Stroke::Char('d')]);
    let keys = |offers: Offers<()>| Keyboard::default().over(offers, |_| ());
    let drawn = |offers, above, of, name| bottom_line(&keys(offers), Here { above, of, name });
    let all = |previous: Can<()>, next: Can<()>| {
        crate::offers![
            DONE => Can::now(()),
            Verb::UP => Can::now(()),
            Verb::PREVIOUS => previous,
            Verb::NEXT => next,
            Verb::TAKE_OUT => Can::now(()),
            Verb::FILL => Can::now(()),
        ]
    };
    let root = || crate::offers![Verb::UP => Can::now(())];
    crate::catalogue::states(
        "bottom_line",
        [
            (
                "a thing in its list",
                drawn(
                    all(Can::now(()), Can::now(())),
                    Above::Page("Errands"),
                    Some((3, 7)),
                    "Book the ferry",
                ),
            ),
            (
                "the first, with long names",
                drawn(
                    all(Can::not("First"), Can::now(())),
                    Above::Page("Everything that has to happen before the autumn"),
                    Some((1, 7)),
                    "Ask the harbour office about the winter timetable",
                ),
            ),
            (
                "a root with Home",
                drawn(root(), Above::Home, None, "Errands"),
            ),
            (
                "a root alone",
                drawn(Offers::default(), Above::Nothing, None, "Errands"),
            ),
        ],
    )
}
