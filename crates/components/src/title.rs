use partnames::gap::{Mark, STILL_TRYING};
use partnames::node::text;
use partnames::{Moment, Node, view};

use crate::instant::instant;
use crate::sentence::Sentence;

/// The time that a thing has: an instant, or words for what is no instant ("since May"). A length of time is a fact.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Time {
    At(Moment),
    Words(String),
}

impl Time {
    pub(crate) fn node<A: Clone + 'static>(&self) -> Node<A> {
        view! { Span "when" [match self {
            Time::At(moment) => instant(*moment),
            Time::Words(words) => text(words.as_str()),
        }] }
    }
}

impl From<Moment> for Time {
    fn from(moment: Moment) -> Self {
        Time::At(moment)
    }
}

impl From<&str> for Time {
    fn from(words: &str) -> Self {
        Time::Words(words.to_owned())
    }
}

impl From<String> for Time {
    fn from(words: String) -> Self {
        Time::Words(words)
    }
}

/// What a thing is called, over its time and a run of facts about it: the head of its page, and of its row in a list.
/// Plain words are a title alone. The look draws the mark between two facts, so no caller types one.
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
    when: Option<Time>,
    facts: Vec<Sentence>,
    write: Write,
}

/// How the last write of a thing stands. One that is not kept yet says so in place of the facts, and of a time on
/// their line.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Write {
    Kept,
    StillTrying,
    Refused(String),
}

impl Title {
    #[must_use]
    pub fn new(words: impl Into<String>) -> Self {
        Self {
            words: words.into(),
            when: None,
            facts: Vec::new(),
            write: Write::Kept,
        }
    }

    /// When it is or was, before the facts, or on a wide list at the end of the title's line.
    #[must_use]
    pub fn when(mut self, when: impl Into<Time>) -> Self {
        self.when = Some(when.into());
        self
    }

    /// The facts under the title, in order. A fact may hold a link.
    #[must_use]
    pub fn facts(mut self, run: impl IntoIterator<Item: Into<Sentence>>) -> Self {
        self.facts = run.into_iter().map(Into::into).collect();
        self
    }

    /// The title, with how its last write stands. A quiet one changes nothing, one that has gone on past ten seconds
    /// says so in place of the facts, and a refused one says the store's whole words. A time that stands before the facts
    /// makes room for the words, and one at the end of the title's line makes room for a refusal alone.
    #[must_use]
    pub fn under(self, mark: Mark<'_>) -> Self {
        let write = match mark {
            Mark::Quiet => self.write,
            Mark::StillTrying => Write::StillTrying,
            Mark::Refused { words } => Write::Refused(words.to_owned()),
        };
        Self { write, ..self }
    }

    /// The line under the title. It is there without facts too, and then it takes no room, so a mark that comes adds no
    /// element.
    pub(crate) fn line<A: Clone + 'static>(&self) -> Node<A> {
        match (&self.write, &self.when) {
            (Write::Kept, None) => view! { P "facts" [parted(&self.facts)] },
            (Write::Kept, Some(when)) => {
                view! { P "facts" [when.node(), " ", view! { Span "run" [parted(&self.facts)] }] }
            }
            (Write::StillTrying, None) => view! { P "facts" [STILL_TRYING] },
            (Write::StillTrying, Some(when)) => {
                let said = view! { Span "run" [view! { Span "fact" [STILL_TRYING] }] };
                view! { P "facts trying" [when.node(), " ", said] }
            }
            (Write::Refused(words), _) => refused(words),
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
