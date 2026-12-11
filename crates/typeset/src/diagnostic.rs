//! What the compiler said, as values: a severity, a message, hints and, where it is about a place in a file, which place.
//! A page that underlines the words takes `from`/`to`; the text of the viewer is [`Diagnostic`]'s `Display`, the only place
//! that makes it.

use std::fmt;

use serde::Serialize;
use typst::diag::{Severity as TypstSeverity, SourceDiagnostic};
use typst::{World, WorldExt};

use crate::offsets::Offsets;
use crate::world::{Compilation, key_of};

#[derive(Serialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warning,
}

impl fmt::Display for Severity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Severity::Error => "error",
            Severity::Warning => "warning",
        })
    }
}

/// A range of a file the diagnostic is about. `file` is the key the file was set under; `from` and `to` are UTF-16 offsets
/// into its text; `line` and `column` are where `from` is, counted from 1, the column in characters.
#[derive(Serialize, Clone, PartialEq, Eq, Debug)]
pub struct Place {
    pub file: String,
    pub from: usize,
    pub to: usize,
    pub line: usize,
    pub column: usize,
}

#[derive(Serialize, Clone, PartialEq, Eq, Debug)]
pub struct Diagnostic {
    pub severity: Severity,
    pub message: String,
    pub hints: Vec<String>,
    /// Absent where the diagnostic is about no file, such as a path that names none.
    #[serde(flatten)]
    pub place: Option<Place>,
}

impl Diagnostic {
    /// An error about no place.
    pub fn error(message: impl Into<String>) -> Diagnostic {
        Diagnostic {
            severity: Severity::Error,
            message: message.into(),
            hints: Vec::new(),
            place: None,
        }
    }

    pub(crate) fn of(world: &Compilation<'_>, diagnostic: &SourceDiagnostic) -> Diagnostic {
        let place = diagnostic.span.id().and_then(|id| {
            let text = world.text(id)?;
            let bytes = world.range(diagnostic.span)?;
            let (line, column) = world
                .source(id)
                .ok()?
                .lines()
                .byte_to_line_column(bytes.start)?;
            let offsets = Offsets::of(text);
            Some(Place {
                file: key_of(id),
                from: offsets.utf16(bytes.start),
                to: offsets.utf16(bytes.end),
                line: line + 1,
                column: column + 1,
            })
        });
        Diagnostic {
            severity: match diagnostic.severity {
                TypstSeverity::Error => Severity::Error,
                TypstSeverity::Warning => Severity::Warning,
            },
            message: diagnostic.message.to_string(),
            hints: diagnostic.hints.iter().map(|h| h.v.to_string()).collect(),
            place,
        }
    }
}

/// `path:line:column: severity: message`, the path and position left out where there is no place.
impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(place) = &self.place {
            write!(f, "{}:{}:{}: ", place.file, place.line, place.column)?;
        }
        write!(f, "{}: {}", self.severity, self.message)
    }
}

/// The lines of a list of diagnostics, one each.
pub fn lines(diagnostics: &[Diagnostic]) -> String {
    diagnostics
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join("\n")
}
