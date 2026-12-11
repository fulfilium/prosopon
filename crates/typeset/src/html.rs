//! HTML export: a document compiled for Typst's HTML target, which is not the paged one.

use serde::Serialize;
use typst_html::{HtmlDocument, HtmlOptions};

use crate::{Diagnostic, Typesetter};

/// A document as HTML, and what the compiler warned about on the way.
pub struct Html {
    pub html: String,
    pub warnings: Vec<Diagnostic>,
}

impl Typesetter {
    /// Compiles the file at `main` to one HTML document.
    pub fn compile_html(&mut self, main: &str) -> Result<Html, Vec<Diagnostic>> {
        let world = self
            .project
            .world(main)
            .map_err(|e| vec![Diagnostic::error(e)])?;
        let warned = typst::compile::<HtmlDocument>(&world);
        let warnings = warned
            .warnings
            .iter()
            .map(|diagnostic| Diagnostic::of(&world, diagnostic))
            .collect::<Vec<_>>();
        let encoded = warned
            .output
            .and_then(|document| typst_html::html(&document, &HtmlOptions { pretty: false }));
        let compiled = match encoded {
            Ok(html) => Ok(Html { html, warnings }),
            Err(errors) => Err(warnings
                .into_iter()
                .chain(errors.iter().map(|d| Diagnostic::of(&world, d)))
                .collect()),
        };
        typst::comemo::evict(10);
        compiled
    }
}

/// What JavaScript is given: `{html, diagnostics}`, `html` being `null` where an error stopped the document.
#[derive(Serialize)]
struct Answer {
    html: Option<String>,
    diagnostics: Vec<Diagnostic>,
}

/// `compiled` as the JSON `{html, diagnostics}` that the application reads.
pub fn answer(compiled: Result<Html, Vec<Diagnostic>>) -> Result<String, String> {
    let answer = match compiled {
        Ok(Html { html, warnings }) => Answer {
            html: Some(html),
            diagnostics: warnings,
        },
        Err(diagnostics) => Answer {
            html: None,
            diagnostics,
        },
    };
    serde_json::to_string(&answer).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use crate::{Library, Typesetter};

    #[test]
    fn a_document_is_html_and_an_error_is_a_value_with_its_place() {
        let mut typesetter = Typesetter::new(Library::Open);
        typesetter
            .set_file("/main.typ", "= Hello\n\nA *strong* word.")
            .expect("a path");
        let html = typesetter.compile_html("/main.typ").expect("it compiles");
        assert!(
            html.html.contains("<strong>strong</strong>"),
            "{}",
            html.html
        );

        typesetter.set_file("/main.typ", "é #nope").expect("a path");
        let json = super::answer(typesetter.compile_html("/main.typ")).expect("it serialises");
        let answer: serde_json::Value = serde_json::from_str(&json).expect("JSON");
        assert!(answer["html"].is_null(), "{answer}");
        let error = answer["diagnostics"]
            .as_array()
            .and_then(|all| all.iter().find(|d| d["severity"] == "error"))
            .expect("an error");
        assert_eq!(
            (
                &error["severity"],
                &error["file"],
                &error["from"],
                &error["to"]
            ),
            (&"error".into(), &"/main.typ".into(), &3.into(), &7.into())
        );
    }
}
