use crate::button::button;
use crate::catalogue::Catalogued;
use crate::go::Go;
use crate::label::Label;
use viewtree::{Node, view};

/// Where the way back from a page leads, if anywhere.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Back<A> {
    Nowhere,
    To(Label, Go<A>),
}

/// The frame of a page: the way back (when there is one), the title, and the body, which the caller has already drawn.
///
/// ```
/// use components::{Back, label, page};
/// let home = page("Ada's kitchen", Back::<()>::Nowhere, label("Two cups of flour"));
/// ```
#[must_use]
pub fn page<A: Clone + 'static>(title: impl Into<String>, back: Back<A>, body: Node<A>) -> Node<A> {
    let way = match back {
        Back::Nowhere => Vec::new(),
        Back::To(label, go) => vec![button(label, go)],
    };
    view! {
        Section "shell" [
            view! { Div "masthead" [way, view! { H1 "title" [title.into()] }] },
            body,
        ]
    }
}

/// The frame in each of its states.
#[must_use]
pub(crate) fn catalogue() -> Vec<Catalogued> {
    let body = || view! { P "para" ["Two cups of flour, one egg."] };
    crate::catalogue::states(
        "shell",
        [
            ("top", page("Ada's kitchen", Back::Nowhere, body())),
            (
                "with a way back",
                page(
                    "Pancakes",
                    Back::To("Back".into(), Go::Link("#/".into())),
                    body(),
                ),
            ),
        ],
    )
}
