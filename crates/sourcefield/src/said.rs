//! The worker's words, read once. The shapes are those of `typeset`'s JSON (`highlight`, `compile_html`, `complete` and
//! `hover`); `tests/worker.rs` has the typesetter itself say each and checks it is read.

use serde::Deserialize;
use std::fmt::Write as _;

use crate::wire::{Answer, Ask};

/// The key the text is compiled under, in the worker and in the places the compiler names.
pub const MAIN: &str = "/main.typ";

/// Typst prints this with every HTML compile; it is about the export, not about the text.
const EXPERIMENTAL: &str = "html export is under active development and incomplete";

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Span {
    pub from: u32,
    pub to: u32,
    pub tag: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Place {
    pub file: String,
    pub from: u32,
    pub to: u32,
    pub line: u32,
    pub column: u32,
}

/// What the compiler said, where it said a place in the text: the places of other files mark nothing in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub message: String,
    pub hints: Vec<String>,
    pub place: Option<Place>,
}

impl Problem {
    pub fn refusal(message: impl Into<String>) -> Problem {
        Problem {
            message: message.into(),
            hints: Vec::new(),
            place: None,
        }
    }

    /// `line:column: message (hint: …)`, with no position where there is no place.
    pub fn line(&self) -> String {
        let at = self
            .place
            .as_ref()
            .map_or_else(String::new, |p| format!("{}:{}: ", p.line, p.column));
        let mut line = format!("{at}{}", self.message);
        for hint in &self.hints {
            write!(line, " (hint: {hint})").expect("a string takes writes");
        }
        line
    }
}

/// What the compiler said of a text: a page and its warnings, or what stopped it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Checked {
    Html {
        html: String,
        warnings: Vec<Problem>,
    },
    Failed {
        problems: Vec<Problem>,
    },
}

impl Checked {
    pub fn refused(why: impl Into<String>) -> Checked {
        Checked::Failed {
            problems: vec![Problem::refusal(why)],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Item {
    pub label: String,
    pub insert: String,
    pub cursor: u32,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Offer {
    pub from: u32,
    pub items: Vec<Item>,
}

/// An answer, read: the words are parsed and the answer that could not be had is a refused text or nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Heard {
    Compiled {
        /// The letter it answers.
        at: u64,
        spans: Vec<Span>,
        checked: Checked,
    },
    Offered {
        source: String,
        offer: Option<Offer>,
    },
    Hovered {
        source: String,
        text: String,
    },
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Severity {
    Error,
    Warning,
}

#[derive(Deserialize)]
struct Said {
    severity: Severity,
    message: String,
    hints: Vec<String>,
    #[serde(flatten)]
    place: Option<Place>,
}

#[derive(Deserialize)]
struct Compiled {
    html: Option<String>,
    diagnostics: Vec<Said>,
}

#[derive(Deserialize)]
struct Hover {
    text: String,
}

const SHAPES: [&str; 8] = [
    "rect", "square", "circle", "ellipse", "line", "polygon", "curve", "path",
];

/// The reason the HTML export drops an element, in the owner's words.
fn because(element: &str) -> &'static str {
    match element {
        e if SHAPES.contains(&e) => "shapes have no HTML form",
        "place" => "placed content has no HTML form",
        "h" | "v" => "fixed spacing has no HTML form",
        _ => "it has no HTML form",
    }
}

/// Typst's "ignored" warning in the owner's terms; any other warning keeps Typst's words.
fn plain(mut problem: Problem) -> Problem {
    let element = problem
        .message
        .strip_suffix(" was ignored during HTML export")
        .filter(|e| !e.is_empty() && !e.contains(char::is_whitespace));
    if let Some(element) = element {
        problem.message = format!("{element} is not shown: {}", because(element));
        problem.hints.clear();
    }
    problem
}

/// A warning is not a failure; a diagnostic about another file than the text marks nothing in it.
fn checked(compiled: Compiled) -> Checked {
    let (errors, warnings): (Vec<_>, Vec<_>) = compiled
        .diagnostics
        .into_iter()
        .map(|d| {
            let severity = d.severity;
            let place = d.place.filter(|p| p.file == MAIN);
            (
                severity,
                Problem {
                    message: d.message,
                    hints: d.hints,
                    place,
                },
            )
        })
        .partition(|(severity, _)| matches!(severity, Severity::Error));
    let errors: Vec<Problem> = errors.into_iter().map(|(_, p)| p).collect();
    match (compiled.html, errors.is_empty()) {
        (Some(html), true) => Checked::Html {
            html,
            warnings: warnings
                .into_iter()
                .map(|(_, p)| p)
                .filter(|p| p.message != EXPERIMENTAL)
                .map(plain)
                .collect(),
        },
        (None, true) => Checked::refused("typst produced no document"),
        (_, false) => Checked::Failed { problems: errors },
    }
}

fn unexpected(e: &serde_json::Error) -> Checked {
    Checked::refused(format!("the typesetter answered an unexpected shape: {e}"))
}

impl Answer {
    /// What this says. A shape the typesetter does not have is a text refused, a completion or hover of nothing.
    pub fn heard(self) -> Heard {
        match self {
            Answer::Compiled {
                at,
                spans,
                compiled,
            } => {
                let read = serde_json::from_str(&spans)
                    .and_then(|s| Ok((s, serde_json::from_str::<Compiled>(&compiled)?)));
                match read {
                    Ok((spans, compiled)) => Heard::Compiled {
                        at,
                        spans,
                        checked: checked(compiled),
                    },
                    Err(e) => Heard::Compiled {
                        at,
                        spans: Vec::new(),
                        checked: unexpected(&e),
                    },
                }
            }
            Answer::Offered { source, offer } => Heard::Offered {
                source,
                offer: serde_json::from_str(&offer).unwrap_or(None),
            },
            Answer::Hovered { source, hover } => Heard::Hovered {
                source,
                text: serde_json::from_str::<Option<Hover>>(&hover)
                    .unwrap_or(None)
                    .map_or_else(String::new, |h| h.text),
            },
            Answer::Unanswered { ask, why } => match ask {
                Ask::Compile { at, .. } => Heard::Compiled {
                    at,
                    spans: Vec::new(),
                    checked: Checked::refused(why),
                },
                Ask::Complete { source, .. } => Heard::Offered {
                    source,
                    offer: None,
                },
                Ask::Hover { source, .. } => Heard::Hovered {
                    source,
                    text: String::new(),
                },
            },
        }
    }
}
