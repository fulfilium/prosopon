use partnames::gap::{Mark, STILL_TRYING};
use partnames::node::text;
use partnames::{Node, view};

use crate::sentence::Sentence;

/// What a thing is called, over a run of facts about it: the head of its page, and of its row in a list. Plain words
/// are a title with no facts. The look draws the mark between two facts, so no caller types one.
///
/// ```
/// use components::{Back, Title, item, label, page};
/// use viewtree::gap::Mark;
/// let pears = Title::new("Pear porridge").facts(["15 min", "Breakfast"]);
/// let row = item::<()>(pears.clone()).draw(Mark::StillTrying);
/// let whole = page(pears.under(Mark::StillTrying), Back::<()>::Nowhere, label("80 g oats"));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Title {
    pub(crate) words: String,
    line: Line,
}

/// The line under a title.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Line {
    Facts(Vec<Sentence>),
    StillTrying,
    Refused(String),
}

impl Title {
    #[must_use]
    pub fn new(words: impl Into<String>) -> Self {
        Self {
            words: words.into(),
            line: Line::Facts(Vec::new()),
        }
    }

    /// The facts under the title, in the order they are read. A fact may hold a link.
    #[must_use]
    pub fn facts(mut self, run: impl IntoIterator<Item: Into<Sentence>>) -> Self {
        self.line = Line::Facts(run.into_iter().map(Into::into).collect());
        self
    }

    /// The title of a thing whose last write stands so: a quiet one keeps its facts, one that has gone on past ten seconds
    /// says so in their place, and a refused one says the store's whole words.
    #[must_use]
    pub fn under(self, mark: Mark<'_>) -> Self {
        let line = match mark {
            Mark::Quiet => self.line,
            Mark::StillTrying => Line::StillTrying,
            Mark::Refused { words } => Line::Refused(words.to_owned()),
        };
        Self { line, ..self }
    }

    /// The line under the title. It is there without facts too, and then it takes no room, so a mark that comes adds no
    /// element.
    pub(crate) fn line<A: Clone + 'static>(&self) -> Node<A> {
        match &self.line {
            Line::Facts(run) => view! { P "facts" [parted(run)] },
            Line::StillTrying => view! { P "facts" [STILL_TRYING] },
            Line::Refused(words) => refused(words),
        }
    }
}

/// Why the store refused a thing, on the line under it.
pub(crate) fn refused<A>(words: &str) -> Node<A> {
    view! { P "facts refused" [words] }
}

/// Each fact in a box of its own, with a space between two for a reader and for a copy.
fn parted<A: Clone + 'static>(run: &[Sentence]) -> Vec<Node<A>> {
    let mut nodes = Vec::new();
    for fact in run {
        if !nodes.is_empty() {
            nodes.push(text(" "));
        }
        nodes.push(view! { Span "fact" [fact.nodes()] });
    }
    nodes
}

impl<S: Into<String>> From<S> for Title {
    fn from(words: S) -> Self {
        Self::new(words)
    }
}
