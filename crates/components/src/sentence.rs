use partnames::node::text;
use partnames::{Attr, Moment, Node, view};

use crate::catalogue::Catalogued;
use crate::go::Go;
use crate::instant::instant;

#[derive(Debug, Clone, PartialEq, Eq)]
enum Run {
    Words(String),
    Link { words: String, to: String },
    Instant(Moment),
}

/// Words, links, instants.
///
/// It reads as its words, in order. Sentences in a list join into one, and plain words are a sentence with no link.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sentence(Vec<Run>);

/// A link.
///
/// Its words lead to an address. What acts is a button.
#[must_use]
pub fn link(words: impl Into<String>, address: impl Into<String>) -> Sentence {
    Sentence(vec![Run::Link {
        words: words.into(),
        to: address.into(),
    }])
}

/// Words that follow words are one run of them, and no words are no run.
impl FromIterator<Sentence> for Sentence {
    fn from_iter<T: IntoIterator<Item = Sentence>>(parts: T) -> Self {
        let mut runs: Vec<Run> = Vec::new();
        for run in parts.into_iter().flat_map(|part| part.0) {
            match (runs.last_mut(), run) {
                (_, Run::Words(next)) if next.is_empty() => {}
                (Some(Run::Words(words)), Run::Words(next)) => words.push_str(&next),
                (_, run) => runs.push(run),
            }
        }
        Self(runs)
    }
}

/// The browser writes the instant's words, as [`instant`](crate::instant) does.
impl From<Moment> for Sentence {
    fn from(moment: Moment) -> Self {
        Self(vec![Run::Instant(moment)])
    }
}

impl From<String> for Sentence {
    fn from(words: String) -> Self {
        Self(vec![Run::Words(words)])
    }
}

impl From<&str> for Sentence {
    fn from(words: &str) -> Self {
        words.to_owned().into()
    }
}

impl From<&String> for Sentence {
    fn from(words: &String) -> Self {
        words.clone().into()
    }
}

impl<const N: usize> From<[Sentence; N]> for Sentence {
    fn from(parts: [Sentence; N]) -> Self {
        parts.into_iter().collect()
    }
}

impl From<Vec<Sentence>> for Sentence {
    fn from(parts: Vec<Sentence>) -> Self {
        parts.into_iter().collect()
    }
}

/// Where a line may be broken: at a space that allows it, and before a letter of an East Asian script.
fn breaks(c: char) -> bool {
    (c.is_whitespace() && !matches!(c, '\u{a0}' | '\u{2007}' | '\u{202f}'))
        || (c >= '\u{2e80}' && c.is_alphabetic())
}

impl Sentence {
    /// The runs as a line holds them. A link and what touches it without a place to break stand in one `joint`, which
    /// is one box: it does not break while it fits on a line, and a bracket or a comma never stands alone.
    pub(crate) fn nodes<A: Clone + 'static>(&self) -> Vec<Node<A>> {
        let mut nodes = Vec::new();
        let mut held: Vec<Node<A>> = Vec::new();
        let mut linked = false;
        for (at, run) in self.0.iter().enumerate() {
            match run {
                Run::Link { words, to } => {
                    held.push(Go::tap(
                        Some(Go::Link(to.clone())),
                        "tap link",
                        vec![text(words.as_str())],
                        |a, _| a,
                    ));
                    linked = true;
                }
                Run::Instant(moment) => held.push(instant(*moment)),
                Run::Words(words) => {
                    // What is held is the link or instant that these words touch.
                    let start = if held.is_empty() {
                        0
                    } else {
                        words.find(breaks).unwrap_or(words.len())
                    };
                    let (stuck, rest) = words.split_at(start);
                    if !stuck.is_empty() {
                        held.push(text(stuck));
                    }
                    if rest.is_empty() {
                        continue;
                    }
                    // Words never follow words, so a run after these is a link or an instant.
                    let end = if at + 1 < self.0.len() {
                        rest.char_indices()
                            .rfind(|(_, c)| breaks(*c))
                            .map_or(0, |(i, c)| i + c.len_utf8())
                    } else {
                        rest.len()
                    };
                    let (middle, tail) = rest.split_at(end);
                    if !middle.is_empty() {
                        join(&mut nodes, &mut held, &mut linked);
                        nodes.push(text(middle));
                    }
                    if !tail.is_empty() {
                        held.push(text(tail));
                    }
                }
            }
        }
        join(&mut nodes, &mut held, &mut linked);
        nodes
    }
}

/// Puts what is held on the line: in one box when a link is among it.
fn join<A: Clone + 'static>(nodes: &mut Vec<Node<A>>, held: &mut Vec<Node<A>>, linked: &mut bool) {
    if std::mem::take(linked) {
        nodes.push(view! { Span "joint" [std::mem::take(held)] });
    } else {
        nodes.append(held);
    }
}

/// Type and role.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Telling {
    /// A page's own words.
    Read,
    /// The small type of facts.
    Note,
    /// Small, with the role `status`: "Kept" beside an act.
    Status,
}

/// A paragraph. It has no margin.
///
/// ```
/// use components::{Telling, sentence};
/// sentence::<()>(Telling::Status, "Kept");
/// ```
#[must_use]
pub fn sentence<A: Clone + 'static>(telling: Telling, words: impl Into<Sentence>) -> Node<A> {
    let words = words.into().nodes();
    match telling {
        Telling::Read => view! { P "sentence" [words] },
        Telling::Note => view! { P "sentence small" [words] },
        Telling::Status => view! { P "sentence small" {Attr::Role => "status"} [words] },
    }
}

/// The sentence in each of its states.
#[must_use]
pub(crate) fn catalogue() -> Vec<Catalogued> {
    let ada = || link("Ada Lovelace", "#ada");
    let kitchen = || link("the kitchen", "#kitchen");
    // As `instant`'s own state: a picture of this year's would change at the new year.
    let past_year = || Sentence::from(Moment(1_737_399_840_000));
    crate::catalogue::states(
        "sentence",
        [
            (
                "words, in two paragraphs",
                crate::column([
                    (
                        "key",
                        sentence(
                            Telling::Read,
                            "The spare key is under the second stone by the door, where the ivy starts.",
                        ),
                    ),
                    (
                        "lamp",
                        sentence(
                            Telling::Read,
                            "The lamp in the hall goes out by itself after a minute.",
                        ),
                    ),
                ]),
            ),
            (
                "links in it",
                sentence(
                    Telling::Read,
                    [
                        "Belongs to ".into(),
                        ada(),
                        ", kept in ".into(),
                        kitchen(),
                        " (".into(),
                        link("since May", "#may"),
                        ").".into(),
                    ],
                ),
            ),
            (
                "a link longer than its line, and a word with no place to break",
                sentence(
                    Telling::Read,
                    [
                        "Read ".into(),
                        link(
                            "everything that was ever written down about the second stone by the door",
                            "#stone",
                        ),
                        ", or https://example.test/notes/the-second-stone-by-the-door-and-the-ivy"
                            .into(),
                    ],
                ),
            ),
            (
                "small, words",
                sentence(
                    Telling::Note,
                    "Counted once a day, from what each cook wrote down.",
                ),
            ),
            (
                "small, with a link on one of its lines",
                sentence(Telling::Note, [
                    "Counted once a day, from what each cook wrote down after the meal. A dish that \
                     was cooked twice counts twice, and one that was only planned does not count. The "
                        .into(),
                    link("whole list", "#list"),
                    " has every dish.".into(),
                ]),
            ),
            (
                "small, with an instant",
                sentence(Telling::Note, ["As of ".into(), past_year(), ".".into()]),
            ),
            ("a status", sentence(Telling::Status, "Kept")),
        ],
    )
}
