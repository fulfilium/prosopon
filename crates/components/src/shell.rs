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

/// What stands under a page's title, with the page's main act when it has one.
#[derive(Debug, Clone)]
pub enum Body<A> {
    Plain(Node<A>),
    /// The act stays at the foot of the screen while the body scrolls.
    Acting(Node<A>, Label, Go<A>),
}

impl<A> From<Node<A>> for Body<A> {
    fn from(body: Node<A>) -> Self {
        Self::Plain(body)
    }
}

/// The frame of a page: the way back (when there is one), the title, and the body, which the caller has already drawn.
///
/// ```
/// use components::{Back, label, page};
/// let home = page("Ada's kitchen", Back::<()>::Nowhere, label("Two cups of flour"));
/// ```
///
/// A main act goes with the body, and clears the end of it:
///
/// ```
/// use components::{Back, Body, Go, label, page};
/// let body = Body::Acting(label("Two cups of flour"), "Add".into(), Go::Act(()));
/// let home = page("Ada's kitchen", Back::Nowhere, body);
/// ```
#[must_use]
pub fn page<A: Clone + 'static>(
    title: impl Into<String>,
    back: Back<A>,
    body: impl Into<Body<A>>,
) -> Node<A> {
    let way = match back {
        Back::Nowhere => Vec::new(),
        Back::To(label, go) => vec![button(label, go)],
    };
    let (body, foot) = match body.into() {
        Body::Plain(body) => (body, Vec::new()),
        Body::Acting(body, label, go) => {
            (body, vec![view! { Div "shell-act" [button(label, go)] }])
        }
    };
    view! {
        Section "shell" [
            view! { Div "masthead" [way, view! { H1 "title" [title.into()] }] },
            body,
            foot,
        ]
    }
}

/// The frame in each of its states.
#[must_use]
pub(crate) fn catalogue() -> Vec<Catalogued> {
    let body = || view! { P "para" ["Two cups of flour, one egg."] };
    let long =
        || crate::column((1..=30).map(|n| (n.to_string(), crate::label(format!("Recipe {n}")))));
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
            (
                "with its main act, over a long body",
                page(
                    "Recipes",
                    Back::Nowhere,
                    Body::Acting(long(), "Add".into(), Go::Link("#/add".into())),
                ),
            ),
        ],
    )
}
