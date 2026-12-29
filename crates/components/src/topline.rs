use std::fmt::Display;

use partnames::Attr::{Class, Data, Role};
use partnames::node::{Never, el};
use partnames::replica::Network;
use partnames::{Node, Tag, view};

use crate::catalogue::Catalogued;
use crate::disclosure::{Disclosure, Fold, chevron};
use crate::label::Shows;
use crate::layers::{LayerId, Opener};
use crate::sheet::{Edge, Sheet};
use crate::shell::{Bar, Body, Parts, Shell};

/// What the matter in the middle of an app's bar asks of the person. Each is a shape of its own in the bar's mark.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Matter {
    /// Nothing: an empty ring.
    Nothing,
    /// Nothing yet, because it is still at work: a ring filled by half.
    UnderWay,
    /// An answer or an act: a full disc.
    NeedsYou,
    /// To know that it failed: a full square with an exclamation mark cut out of it.
    Failed,
}

/// What the middle of an app's bar says.
///
/// The bar shows the first form that fits, each with the mark before it, and a screen reader hears the longest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum News {
    /// Nothing. The middle is its mark, an empty ring, without words, and a screen reader hears these words.
    Quiet(String),
    /// One sentence in forms, each shorter than the one before it.
    ///
    /// No screen reader hears the mark, so `longest` says in words what `matter` and `network` draw: `Offline` is a
    /// stroke through the mark, whatever the matter.
    ///
    /// `aside` comes by itself under the bar, until the app gives `None`: for news that somebody who reads the page would
    /// miss in the middle. A press on it opens the panel. No line of the page moves as it comes or goes, and it is not
    /// drawn while the panel is open.
    Said {
        matter: Matter,
        network: Network,
        longest: String,
        shorter: Vec<String>,
        aside: Option<String>,
    },
}

impl News {
    fn longest(&self) -> &str {
        match self {
            Self::Quiet(words) => words,
            Self::Said { longest, .. } => longest,
        }
    }

    fn shows(&self) -> Shows {
        let drawn = match self {
            Self::Quiet(_) => {
                view! { Span "news-form" [mark(Matter::Nothing, Network::Online), chevron()] }
            }
            Self::Said {
                matter,
                network,
                longest,
                shorter,
                ..
            } => forms(&|| mark(*matter, *network), longest, shorter),
        };
        Shows::drawn(self.longest(), vec![drawn])
    }

    fn aside(&self) -> Option<&str> {
        match self {
            Self::Quiet(_) => None,
            Self::Said { aside, .. } => aside.as_deref(),
        }
    }
}

/// The mark is a shape without words, which a screen reader passes over.
fn mark(matter: Matter, network: Network) -> Node<Never> {
    let matter = match matter {
        Matter::Nothing => "nothing",
        Matter::UnderWay => "under-way",
        Matter::NeedsYou => "needs-you",
        Matter::Failed => "failed",
    };
    let network = match network {
        Network::Online => "online",
        Network::Offline => "offline",
    };
    view! { Span "news-mark" {Data("matter") => matter, Data("network") => network} [] }
}

/// A form, and before it the room where the shorter ones stand when the line does not hold it (`components.css`).
fn forms(mark: &dyn Fn() -> Node<Never>, form: &str, shorter: &[String]) -> Node<Never> {
    let words = view! { Span "news-words" [form.to_owned()] };
    let form = view! { Span "news-form" [mark(), words, chevron()] };
    match shorter.split_first() {
        None => form,
        Some((next, shorter)) => view! {
            Span "news-fit" [view! { Span "news-rest" [forms(mark, next, shorter)] }, form]
        },
    }
}

/// The one bar of an app, always in view, with what the app says in its middle.
///
/// A press on the middle opens or shuts the panel under the bar, whatever is said. Where the way back, the middle and
/// the act stand depends on the window's width and on the columns the app sets, never on what they hold.
#[derive(Debug, Clone)]
pub struct Topline<A> {
    news: News,
    layer: LayerId,
    fold: Fold,
    flip: A,
    tabs: Option<Node<A>>,
}

impl<A: Clone + 'static> Topline<A> {
    /// `fold` says whether the panel is open, and `flip` is the press on the middle. `layer` names the panel in the
    /// page's [`Stack`](crate::stack::Stack).
    ///
    /// ```
    /// use components::layers::LayerId;
    /// use components::{Back, Fold, Matter, News, Shell, Topline, label};
    /// use viewtree::replica::Network;
    /// let news = News::Said {
    ///     matter: Matter::Failed,
    ///     network: Network::Online,
    ///     longest: "3 letters were not sent".into(),
    ///     shorter: vec!["3 not sent".into(), "3".into()],
    ///     aside: Some("Lunch? and 2 more were not sent.".into()),
    /// };
    /// let grace = Shell::new("Grace", Back::Nowhere, label("Lunch?"));
    /// let page = Topline::new(LayerId("panel"), news, Fold::Shut, "flip").over("grace", grace, || label("Ada, Bo and Eve"));
    /// ```
    #[must_use]
    pub fn new(layer: LayerId, news: News, fold: Fold, flip: A) -> Self {
        Self {
            news,
            layer,
            fold,
            flip,
            tabs: None,
        }
    }

    /// The app's tabs: between the way back and the middle in a wide window, and under them in a narrow one.
    #[must_use]
    pub fn with_tabs(mut self, tabs: Node<A>) -> Self {
        self.tabs = Some(tabs);
        self
    }

    /// `shell` under this bar, which takes the page's two ends, and `inside` in the panel over it while the fold is open.
    /// `place` names the page: another place has elements of its own under the same bar.
    #[must_use]
    pub fn over<B: Into<Body<A>>>(
        self,
        place: impl Display,
        shell: Shell<A>,
        inside: impl FnOnce() -> B,
    ) -> Node<A> {
        let Parts {
            back,
            beside,
            stays,
            class,
            rest,
        } = shell.parts();
        let (bar, panel) = self.drawn((back, beside), stays, inside);
        let page = el(Tag::Section).set(Class, class).child(rest).node();
        el(Tag::Div)
            .set(Class, "topped")
            .named(
                [("bar".to_owned(), bar), (format!("page {place}"), page)]
                    .into_iter()
                    .chain(panel.map(|panel| ("panel".to_owned(), panel))),
            )
            .node()
    }

    /// The bar with no page under it, for an app that draws its pages another way: `bar` has the page's two ends, and
    /// `inside` stands in the panel while the fold is open. It stays at the top of the element that it is drawn in.
    #[must_use]
    pub fn alone<B: Into<Body<A>>>(
        self,
        bar: impl Into<Bar<A>>,
        inside: impl FnOnce() -> B,
    ) -> Node<A> {
        let (bar, panel) = self.drawn(bar.into().ends(), None, inside);
        el(Tag::Div)
            .set(Class, "topline-alone")
            .named(
                [("bar".to_owned(), bar)]
                    .into_iter()
                    .chain(panel.map(|panel| ("panel".to_owned(), panel))),
            )
            .node()
    }

    /// The bar between its two ends, with what `stays` in it of the page, and its panel while the fold is open.
    fn drawn<B: Into<Body<A>>>(
        self,
        (back, beside): (Option<Node<A>>, Option<Node<A>>),
        stays: Option<Node<A>>,
        inside: impl FnOnce() -> B,
    ) -> (Node<A>, Option<Node<A>>) {
        let body_id = format!("{}-body", self.layer.0);
        let shows = self.news.shows();
        let middle = Disclosure::new(shows.clone(), self.fold, &body_id)
            .button("tap fold news", self.flip.clone())
            .child(shows.nodes())
            .node();
        let aside = match self.fold {
            Fold::Shut => self.news.aside(),
            Fold::Open => None,
        };
        let aside = aside.map(|words| {
            Disclosure::new(words, self.fold, &body_id)
                .button("tap fold", self.flip.clone())
                .child(vec![
                    view! { Span "topline-words" [words.to_owned()] },
                    chevron(),
                ])
                .node()
        });
        let words = self.news.longest();
        let panel = Sheet::new(
            self.layer,
            words,
            self.fold,
            body_id,
            Edge::Head,
            Opener::Page,
        );
        let tabs = self.tabs.map(|tabs| view! { Div "topline-tabs" [tabs] });
        // The ends are drawn when they are empty too, so that the middle stays the same element from page to page.
        let bar = view! {
            Div "topline" {Data("head") => ""} [
                view! { Div "topline-line" [
                    view! { Div "topline-way" [back] },
                    tabs,
                    middle,
                    view! { Div "topline-act" [beside] },
                ] },
                stays,
                // A screen reader hears what comes into a region that stood there before.
                view! { Div "topline-says" {Data("head") => "", Role => "status"} [aside] },
            ]
        };
        (bar, panel.drawn(self.flip, inside))
    }
}

/// The bar in its states with the panel shut. The panel under it is a [`Sheet`]'s to show.
#[must_use]
pub(crate) fn catalogue() -> Vec<Catalogued> {
    use crate::{Back, Bar, Go, button};
    let quiet = || News::Quiet("Nothing needs you".to_owned());
    let saying = |aside: Option<&str>| News::Said {
        matter: Matter::Failed,
        network: Network::Online,
        longest: "3 letters were not sent".to_owned(),
        shorter: vec!["3 not sent".to_owned(), "3".to_owned()],
        aside: aside.map(str::to_owned),
    };
    let said = || saying(None);
    let back = |words: &str| Back::To(words.into(), Go::Link("#/".into()));
    let more = |back: Back<()>| back.beside("More", Go::Act(()));
    let topped = |news, bar: Bar<()>, tabs: Option<Node<()>>| {
        let shell = Shell::new("Grace", bar, crate::label("Lunch on Friday?"));
        let line = Topline::new(LayerId("panel"), news, Fold::Shut, ());
        match tabs {
            Some(tabs) => line.with_tabs(tabs),
            None => line,
        }
        .over("grace", shell, || crate::label("Ada, Bo and Eve"))
    };
    let tabs = || {
        crate::row([
            ("talks", button("Talks", Go::Act(()))),
            ("people", button("People", Go::Act(()))),
        ])
    };
    let states = [
        (
            "nothing to say",
            topped(quiet(), Back::Nowhere.into(), None),
        ),
        (
            "nothing to say, between two ends",
            topped(quiet(), more(back("Talks")), None),
        ),
        ("said", topped(said(), Back::Nowhere.into(), None)),
        (
            "said, between two ends",
            topped(said(), more(back("Talks")), None),
        ),
        (
            "said, after a long way back",
            topped(
                said(),
                more(back("Everything Ada wrote in the spring")),
                None,
            ),
        ),
        (
            "said, with tabs",
            topped(said(), more(back("Talks")), Some(tabs())),
        ),
        (
            "said by itself",
            topped(
                saying(Some("Lunch on Friday? and 2 more were not sent.")),
                more(back("Talks")),
                None,
            ),
        ),
    ];
    crate::catalogue::states("topline", states.into_iter().chain(marked()))
}

/// The other marks, in a bar with no page under it.
fn marked() -> impl Iterator<Item = (&'static str, Node<()>)> {
    use crate::{Back, Go, label};
    let marks = [
        (
            "something new",
            Matter::Nothing,
            Network::Online,
            "New version",
            "New",
        ),
        (
            "under way",
            Matter::UnderWay,
            Network::Online,
            "Sending 2 letters",
            "Sending",
        ),
        (
            "needs an answer",
            Matter::NeedsYou,
            Network::Online,
            "Grace asks you",
            "1 asks",
        ),
        (
            "offline",
            Matter::Nothing,
            Network::Offline,
            "You are offline",
            "Offline",
        ),
        (
            "failed while offline",
            Matter::Failed,
            Network::Offline,
            "3 letters were not sent, offline",
            "3 failed",
        ),
    ];
    marks
        .into_iter()
        .map(|(name, matter, network, longest, shorter)| {
            let news = News::Said {
                matter,
                network,
                longest: longest.to_owned(),
                shorter: vec![shorter.to_owned()],
                aside: None,
            };
            let back = Back::To("Talks".into(), Go::Link("#/".into()));
            let line = Topline::new(LayerId("panel"), news, Fold::Shut, ());
            let bar = back.beside("More", Go::Act(()));
            (name, line.alone(bar, || label("Ada, Bo and Eve")))
        })
}
