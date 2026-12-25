use partnames::node::text;
use partnames::{Node, view};

use crate::catalogue::Catalogued;
use crate::go::Go;

/// One run of a [`Sentence`]: words, or words that lead to an address.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Piece {
    Words(String),
    Link { words: String, to: String },
}

/// Words that lead to an address. What acts is a button.
#[must_use]
pub fn link(words: impl Into<String>, address: impl Into<String>) -> Piece {
    Piece::Link {
        words: words.into(),
        to: address.into(),
    }
}

/// A run of words with links in it. It reads as the words of its pieces, in order. Plain words are a sentence with no
/// link.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sentence(Vec<Piece>);

impl<S: Into<String>> From<S> for Piece {
    fn from(words: S) -> Self {
        Self::Words(words.into())
    }
}

impl From<&str> for Sentence {
    fn from(words: &str) -> Self {
        Self(vec![words.into()])
    }
}

impl From<String> for Sentence {
    fn from(words: String) -> Self {
        Self(vec![words.into()])
    }
}

impl From<&String> for Sentence {
    fn from(words: &String) -> Self {
        Self(vec![words.into()])
    }
}

impl<const N: usize> From<[Piece; N]> for Sentence {
    fn from(pieces: [Piece; N]) -> Self {
        Vec::from(pieces).into()
    }
}

/// Words that follow words are one run of them, and no words are no piece.
impl From<Vec<Piece>> for Sentence {
    fn from(pieces: Vec<Piece>) -> Self {
        let mut run: Vec<Piece> = Vec::with_capacity(pieces.len());
        for piece in pieces {
            match (run.last_mut(), piece) {
                (_, Piece::Words(next)) if next.is_empty() => {}
                (Some(Piece::Words(words)), Piece::Words(next)) => words.push_str(&next),
                (_, piece) => run.push(piece),
            }
        }
        Self(run)
    }
}

/// Where a line may be broken: at a space that allows it, and before a letter of an East Asian script.
fn breaks(c: char) -> bool {
    (c.is_whitespace() && !matches!(c, '\u{a0}' | '\u{2007}' | '\u{202f}'))
        || (c >= '\u{2e80}' && c.is_alphabetic())
}

impl Sentence {
    /// The pieces as a line holds them. A link and what touches it without a place to break stand in one `joint`, which
    /// is one box: it does not break while it fits on a line, and a bracket or a comma never stands alone.
    pub(crate) fn nodes<A: Clone + 'static>(&self) -> Vec<Node<A>> {
        let mut nodes = Vec::new();
        let mut held: Vec<Node<A>> = Vec::new();
        let mut linked = false;
        for (at, piece) in self.0.iter().enumerate() {
            match piece {
                Piece::Link { words, to } => {
                    held.push(Go::tap(
                        Some(Go::Link(to.clone())),
                        "tap link",
                        vec![text(words.as_str())],
                        |a, _| a,
                    ));
                    linked = true;
                }
                Piece::Words(words) => {
                    let after_link = matches!(
                        at.checked_sub(1).map(|i| &self.0[i]),
                        Some(Piece::Link { .. })
                    );
                    let before_link = matches!(self.0.get(at + 1), Some(Piece::Link { .. }));
                    let start = if after_link {
                        words.find(breaks).unwrap_or(words.len())
                    } else {
                        0
                    };
                    let (head, rest) = words.split_at(start);
                    if !head.is_empty() {
                        held.push(text(head));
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

/// A paragraph: a sentence that stands by itself. It brings no margin, so what holds it parts it from the next.
///
/// ```
/// use components::{column, link, sentence};
/// let words = column::<()>([
///     ("key".to_owned(), sentence("Under the second stone.")),
///     ("whose".to_owned(), sentence(["Belongs to ".into(), link("Ada", "/people/ada"), ".".into()])),
/// ]);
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
