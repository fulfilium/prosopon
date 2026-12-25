use partnames::node::text;
use partnames::{Node, view};

use crate::catalogue::Catalogued;
use crate::go::Go;

#[derive(Debug, Clone, PartialEq, Eq)]
enum Run {
    Words(String),
    Link { words: String, to: String },
}

/// Words and links.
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
                Run::Words(words) => {
                    let after_link = matches!(
                        at.checked_sub(1).map(|i| &self.0[i]),
                        Some(Run::Link { .. })
                    );
                    let before_link = matches!(self.0.get(at + 1), Some(Run::Link { .. }));
                    let start = if after_link {
                        words.find(breaks).unwrap_or(words.len())
                    } else {
                        0
                    };
                    let (stuck, rest) = words.split_at(start);
                    if !stuck.is_empty() {
                        held.push(text(stuck));
                    }
                    if rest.is_empty() {
                        continue;
                    }
                    let end = if before_link {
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

/// A paragraph. It brings no margin, so what holds it parts it from the next.
///
/// ```
/// use components::{link, sentence};
/// let by = sentence::<()>([link("Ada", "/ada")]);
/// ```
#[must_use]
pub fn sentence<A: Clone + 'static>(words: impl Into<Sentence>) -> Node<A> {
    view! { P "sentence" [words.into().nodes()] }
}

/// The sentence in each of its states.
#[must_use]
pub(crate) fn catalogue() -> Vec<Catalogued> {
    let ada = || link("Ada Lovelace", "#ada");
    let kitchen = || link("the kitchen", "#kitchen");
    crate::catalogue::states(
        "sentence",
        [
            (
                "words, in two paragraphs",
                crate::column([
                    (
                        "key",
                        sentence(
                            "The spare key is under the second stone by the door, where the ivy starts.",
                        ),
                    ),
                    (
                        "lamp",
                        sentence("The lamp in the hall goes out by itself after a minute."),
                    ),
                ]),
            ),
            (
                "links in it",
                sentence([
                    "Belongs to ".into(),
                    ada(),
                    ", kept in ".into(),
                    kitchen(),
                    " (".into(),
                    link("since May", "#may"),
                    ").".into(),
                ]),
            ),
            (
                "a link longer than its line, and a word with no place to break",
                sentence([
                    "Read ".into(),
                    link(
                        "everything that was ever written down about the second stone by the door",
                        "#stone",
                    ),
                    ", or https://example.test/notes/the-second-stone-by-the-door-and-the-ivy"
                        .into(),
                ]),
            ),
        ],
    )
}
