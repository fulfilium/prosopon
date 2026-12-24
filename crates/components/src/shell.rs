use crate::button::{button, main_act, way_back};
use crate::catalogue::Catalogued;
use crate::go::Go;
use crate::label::Label;
use crate::title::Title;
use viewtree::gap::Mark;
use viewtree::{Node, view};

/// Where the way back from a page leads, if anywhere.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Back<A> {
    Nowhere,
    To(Label, Go<A>),
}

impl<A> Back<A> {
    /// This way back, with one more act at the other end of its line.
    ///
    /// ```
    /// use components::{Back, Go, label, page};
    /// let back = Back::To("Recipes".into(), Go::Act("back")).beside("More", Go::Act("more"));
    /// let recipe = page("Pear porridge", back, label("80 g oats"));
    /// ```
    #[must_use]
    pub fn beside(self, label: impl Into<Label>, go: Go<A>) -> Bar<A> {
        Bar {
            back: self,
            beside: Some((label.into(), go)),
        }
    }
}

/// The line over a page's title: the way back at its start, and at most one act at its end.
#[derive(Debug, Clone)]
pub struct Bar<A> {
    back: Back<A>,
    beside: Option<(Label, Go<A>)>,
}

impl<A> From<Back<A>> for Bar<A> {
    fn from(back: Back<A>) -> Self {
        Self { back, beside: None }
    }
}

/// What a page or a sheet holds, with its main act when it has one. Nothing else draws a main act.
#[derive(Debug, Clone)]
pub enum Body<A> {
    Plain(Node<A>),
    /// The act's label, and what a press does or why it cannot be done yet. A page has it beside its title, a sheet at
    /// its foot.
    Acting(Node<A>, Label, Result<Go<A>, String>),
}

impl<A> From<Node<A>> for Body<A> {
    fn from(body: Node<A>) -> Self {
        Self::Plain(body)
    }
}

impl<A: Clone + 'static> Body<A> {
    /// The body and its main act, drawn.
    pub(crate) fn drawn(self) -> (Node<A>, Option<Node<A>>) {
        match self {
            Self::Plain(body) => (body, None),
            Self::Acting(body, label, go) => (body, Some(main_act(&label, go))),
        }
    }
}

/// The frame of a page: the way back (when there is one), the title, and the body, which the caller has already drawn.
///
/// ```
/// use components::{Back, label, page};
/// let home = page("Ada's kitchen", Back::<()>::Nowhere, label("Two cups of flour"));
/// ```
///
/// A main act goes with the body:
///
/// ```
/// use components::{Back, Body, Go, label, page};
/// let body = Body::Acting(label("Two cups of flour"), "Add".into(), Ok(Go::Act(())));
/// let home = page("Ada's kitchen", Back::Nowhere, body);
/// ```
#[must_use]
pub fn page<A: Clone + 'static>(
    title: impl Into<Title>,
    bar: impl Into<Bar<A>>,
    body: impl Into<Body<A>>,
) -> Node<A> {
    let Bar { back, beside } = bar.into();
    let back = match back {
        Back::Nowhere => None,
        Back::To(label, go) => Some(way_back(&label, go)),
    };
    let ends: Vec<Node<A>> = back
        .into_iter()
        .chain(beside.map(|(label, go)| button(label, go)))
        .collect();
    let bar = (!ends.is_empty()).then(|| view! { Div "shell-bar" [ends] });
    let (body, act) = body.into().drawn();
    let title = title.into();
    let facts = title.line();
    let title = view! { Div "titled" [view! { H1 "title" [title.words] }, facts] };
    view! {
        Section "shell" [
            bar,
            view! { Div "masthead" [title, act] },
            body,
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
                "with a way back and an act beside it, and facts",
                page(
                    Title::new("Pancakes").facts(["20 min", "Breakfast"]),
                    Back::To("Recipes".into(), Go::Link("#/".into()))
                        .beside("More", Go::Link("#/more".into())),
                    body(),
                ),
            ),
            (
                "not saved yet",
                page(
                    Title::new("Pancakes").under(Mark::StillTrying),
                    Back::Nowhere,
                    body(),
                ),
            ),
            (
                "refused",
                page(
                    Title::new("Pancakes").under(Mark::Refused {
                        words: "Only the people of this box may change it.",
                    }),
                    Back::Nowhere,
                    body(),
                ),
            ),
            (
                "with a main act that cannot be done yet",
                page(
                    "Recipes",
                    Back::Nowhere,
                    Body::Acting(body(), "Add".into(), Err("The box is full".to_owned())),
                ),
            ),
            (
                "with its main act, over a long body",
                page(
                    "Recipes",
                    Back::Nowhere,
                    Body::Acting(long(), "Add".into(), Ok(Go::Link("#/add".into()))),
                ),
            ),
        ],
    )
}
