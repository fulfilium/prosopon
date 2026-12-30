use partnames::Attr::{AriaCurrent, AriaLabel, Class, Data, Role};
use partnames::{Node, view};

use crate::catalogue::Catalogued;
use crate::go::Go;
use crate::label::Label;
use crate::senses::heard_only;

/// Where a destination stands against what is on the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Here {
    /// The person is in it.
    Focused,
    /// It is on the screen too, beside the one the person is in.
    Shown,
    Away,
}

/// What a screen reader says after the name of one that is on the screen too.
const SHOWN: &str = ", also on the screen";

/// The places a person can go to, each a link that is always there: the one they are in is filled, and the others on the
/// screen have an outline. No name moves when they go from one to another.
///
/// ```
/// use components::{Here, destinations};
/// let bar = destinations::<()>("Applications", [
///     (Here::Focused, "Notes".into(), "#/".to_owned()),
///     (Here::Shown, "Letters".into(), "#/mail".to_owned()),
///     (Here::Away, "Talks".into(), "#/talks".to_owned()),
/// ]);
/// ```
#[must_use]
pub fn destinations<A: Clone + 'static>(
    said: &str,
    places: impl IntoIterator<Item = (Here, Label, String)>,
) -> Node<A> {
    let links: Vec<Node<A>> = places
        .into_iter()
        .map(|(here, label, to)| {
            let (current, shown) = match here {
                Here::Focused => (Some("true"), None),
                Here::Shown => (None, Some("")),
                Here::Away => (None, None),
            };
            let mut words = label.nodes();
            words.extend(shown.map(|_| heard_only(SHOWN)));
            Go::tap(Some(Go::Link(to)), "tap", words, |e, _| {
                e.set(AriaCurrent, current).set(Data("shown"), shown)
            })
        })
        .collect();
    view! { Div {Class => "choice destinations", Role => "group", AriaLabel => said} [links] }
}

/// One place alone on the screen, and one with others beside it.
#[must_use]
pub(crate) fn catalogue() -> Vec<Catalogued> {
    let bar = |here: [Here; 4]| {
        let names = ["Notes", "Letters", "Talks", "Outline"];
        let places = here
            .into_iter()
            .zip(names)
            .map(|(here, name)| (here, name.into(), format!("#/{name}")));
        destinations("Applications", places)
    };
    crate::catalogue::states(
        "destinations",
        [
            (
                "one on the screen",
                bar([Here::Focused, Here::Away, Here::Away, Here::Away]),
            ),
            (
                "others on the screen too",
                bar([Here::Shown, Here::Focused, Here::Away, Here::Shown]),
            ),
        ],
    )
}
