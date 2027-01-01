use std::num::NonZeroU8;

use crate::button::{button, main_act, way_back};
use crate::catalogue::Catalogued;
use crate::disclosure::{Disclosure, Fold};
use crate::field::{Field, Kind, Unkeyed, field_within};
use crate::go::Go;
use crate::label::Label;
use crate::title::Title;
use partnames::gap::Mark;
use partnames::node::el;
use partnames::{Attr, Node, Tag, view};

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

impl<A: Clone + 'static> Bar<A> {
    /// The way back and the act, each drawn when there is one.
    pub(crate) fn ends(self) -> (Option<Node<A>>, Option<Node<A>>) {
        let back = match self.back {
            Back::Nowhere => None,
            Back::To(label, go) => Some(way_back(&label, go)),
        };
        (back, self.beside.map(|(label, go)| button(label, go)))
    }
}

/// A page's or a sheet's content.
///
/// With its main act when it has one. Nothing else draws a main act.
#[derive(Debug, Clone)]
pub enum Body<A> {
    Plain(Node<A>),
    /// The act's label, and what a press does or why it cannot be done yet. A page has it beside its title, or under a
    /// title that would take more than two lines beside it; a sheet at its foot.
    Acting(Node<A>, Label, Result<Go<A>, String>),
    /// The field that the main act sends, both at the foot, where a page keeps them in view over its scroll.
    Writing(Node<A>, Write<A>),
}

/// A field and beside it the act that sends what it holds.
#[derive(Debug, Clone)]
pub struct Write<A>(Node<A>);

impl<A: Clone + 'static> Write<A> {
    /// The field says its label inside, while it is empty. The act is as in [`Body::Acting`]; why it cannot be done yet is
    /// for a screen reader alone while the field is empty, which says it to the eye.
    ///
    /// ```
    /// use components::{Back, Body, Field, Keyed, Write, label, page};
    /// let words = Field::new("words", "Write to Grace", Keyed::Line { most: None }, "");
    /// let send = Write::new(&words, |_| (), "Send", Err("Write a message first".into()));
    /// let talk = page("Grace", Back::Nowhere, Body::Writing(label("Lunch?"), send));
    /// ```
    #[must_use]
    pub fn new<K: Kind>(
        field: &Field<K>,
        hear: impl Fn(K::Heard) -> A + 'static,
        label: impl Into<Label>,
        act: Result<Go<A>, String>,
    ) -> Self {
        let act = main_act(&label.into(), act);
        Self(view! { Div "write" [field_within(field, hear), act] })
    }
}

impl<A> From<Node<A>> for Body<A> {
    fn from(body: Node<A>) -> Self {
        Self::Plain(body)
    }
}

impl<A> From<crate::Rows<A>> for Body<A> {
    fn from(rows: crate::Rows<A>) -> Self {
        Self::Plain(rows.into())
    }
}

impl<A: Clone + 'static> Body<A> {
    /// The body, and what stands at the foot of a sheet that holds it.
    pub(crate) fn drawn(self) -> (Node<A>, Option<Node<A>>) {
        match self {
            Self::Plain(body) => (body, None),
            Self::Acting(body, label, go) => (body, Some(main_act(&label, go))),
            Self::Writing(body, Write(write)) => (body, Some(write)),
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
    let Parts {
        back,
        beside,
        stays,
        class,
        rest,
    } = Shell::new(title, bar, body).parts();
    let head = stays.as_ref().map(|_| "");
    let line: Vec<Node<A>> = back.into_iter().chain(stays).chain(beside).collect();
    let bar = (!line.is_empty()).then(|| {
        el(Tag::Div)
            .set(Attr::Class, "shell-bar")
            .set(Attr::Data("head"), head)
            .child(line)
            .node()
    });
    el(Tag::Section)
        .set(Attr::Class, class)
        .child(bar)
        .child(rest)
        .node()
}

/// A page whose bar is not drawn yet, for a [`Topline`](crate::Topline) to stand over. [`page`] is one with a bar of its
/// own.
#[derive(Debug, Clone)]
pub struct Shell<A> {
    title: Title,
    bar: Bar<A>,
    body: Body<A>,
}

/// What a page is made of, for the one who draws its bar.
pub(crate) struct Parts<A> {
    pub(crate) back: Option<Node<A>>,
    pub(crate) beside: Option<Node<A>>,
    /// The title of a page to write on. The newest words are at the page's end, so its title stays in view over them.
    pub(crate) stays: Option<Node<A>>,
    pub(crate) class: &'static str,
    pub(crate) rest: Vec<Node<A>>,
}

impl<A: Clone + 'static> Shell<A> {
    #[must_use]
    pub fn new(title: impl Into<Title>, bar: impl Into<Bar<A>>, body: impl Into<Body<A>>) -> Self {
        Self {
            title: title.into(),
            bar: bar.into(),
            body: body.into(),
        }
    }

    pub(crate) fn parts(self) -> Parts<A> {
        let Self { title, bar, body } = self;
        let (back, beside) = bar.ends();
        let facts = title.line();
        // The words are an attribute too, so the look can give the title its room beside an act.
        let words = title.words.clone();
        let title = view! { Div "titled" {Attr::Data("words") => words} [view! { H1 "title" [title.words] }, facts] };
        let (stays, class, rest) = match body {
            Body::Plain(body) => (None, "shell", vec![view! { Div "masthead" [title] }, body]),
            Body::Acting(body, label, go) => (
                None,
                "shell",
                vec![view! { Div "masthead" [title, main_act(&label, go)] }, body],
            ),
            Body::Writing(body, Write(write)) => (
                Some(title),
                "shell writing",
                vec![
                    body,
                    view! { Div "write-foot" {Attr::Data("foot") => "bar"} [write] },
                ],
            ),
        };
        Parts {
            back,
            beside,
            stays,
            class,
            rest,
        }
    }
}

/// A page to write on, with a fold first under its head and an empty field at its foot.
fn writing(title: &str, bar: Bar<()>) -> Node<()> {
    let lines = Unkeyed::Lines {
        most: NonZeroU8::MIN.saturating_add(5),
    };
    let words = Field::new("answer", "Answer", lines, "");
    let send = Err("Write an answer first".to_owned());
    page(
        title,
        bar,
        Body::Writing(
            crate::column([
                (
                    "leave",
                    Disclosure::new("Leave this talk", Fold::Shut, "leave-body").drawn(
                        "",
                        (),
                        Vec::new,
                    ),
                ),
                (
                    "words",
                    crate::sentence(crate::Telling::Read, "Two cups of flour, one egg."),
                ),
            ]),
            Write::new(&words, |_| (), "Send", send),
        ),
    )
}

/// The frame where its words meet its edges: a word too long for the page, and a page to write on.
fn at_the_edges() -> [(&'static str, Node<()>); 4] {
    const ADDRESS: &str = "thesecondstonebythedoorwheretheivystartsandthelampgoesoutbyitself";
    [
        (
            "a word too long for the page",
            page(
                Title::new(ADDRESS).facts([ADDRESS]),
                Back::To("Back".into(), Go::Link("#/".into()))
                    .beside("More", Go::Link("#/more".into())),
                Body::Acting(
                    crate::column([
                        ("words", crate::sentence(crate::Telling::Read, ADDRESS)),
                        (
                            "row",
                            crate::row([
                                ("word", crate::label(ADDRESS)),
                                ("go", crate::button("Open", Go::Act(()))),
                            ]),
                        ),
                        ("act", crate::button(ADDRESS, Go::Act(()))),
                    ]),
                    "Keep".into(),
                    Ok(Go::Act(())),
                ),
            ),
        ),
        (
            "to write on, under a short title",
            writing(
                "Grace",
                Back::To("Talks".into(), Go::Link("#/".into())).into(),
            ),
        ),
        (
            "to write on, under a question",
            writing(
                "What shall we cook when the guests come on Friday?",
                Back::To("Talks".into(), Go::Link("#/".into())).into(),
            ),
        ),
        (
            "to write on, under a question, with an act beside the way back",
            writing(
                "What shall we cook when the guests come on Friday?",
                Back::To("Talks".into(), Go::Link("#/".into()))
                    .beside("Edit", Go::Link("#/edit".into())),
            ),
        ),
    ]
}

/// The frame in each of its states.
#[must_use]
pub(crate) fn catalogue() -> Vec<Catalogued> {
    let body = || crate::sentence(crate::Telling::Read, "Two cups of flour, one egg.");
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
                "a question for its title, with a main act",
                page(
                    "What shall we cook when the guests come on Friday?",
                    Back::Nowhere,
                    Body::Acting(body(), "New recipe".into(), Ok(Go::Link("#/add".into()))),
                ),
            ),
            (
                "a short title with a main act",
                page(
                    "Recipes",
                    Back::Nowhere,
                    Body::Acting(body(), "New recipe".into(), Ok(Go::Link("#/add".into()))),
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
        ]
        .into_iter()
        .chain(at_the_edges()),
    )
}
