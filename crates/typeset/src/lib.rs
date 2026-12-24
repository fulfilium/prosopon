//! Typst for the page, with only what a page that lays out a document needs: the compiler for paged documents and its SVG
//! export. The fonts and the files the document reads come from the page; nothing is read from a disk, a network or a
//! clock (`datetime.today()` is `none`), and no package is available.
//!
//! The module's use is the framework's `typeset.ts`: it sets the document's files, adds the fonts, compiles, and takes the
//! pages as SVG and the values of the `metadata` a label names as JSON.

mod diagnostic;
#[cfg(feature = "html")]
mod html;
#[cfg(feature = "ide")]
mod ide;
mod library;
mod offsets;
#[cfg(feature = "pixels")]
mod pixels;
mod text;
mod world;

pub use diagnostic::{Diagnostic, Place, Severity, lines};
#[cfg(feature = "html")]
pub use html::{Html, answer};
#[cfg(feature = "ide")]
pub use ide::{Completions, Highlight, Hover, HoverKind, Item, highlight, json};
pub use library::Library;
#[cfg(feature = "pixels")]
pub use pixels::Pixels;

use typst::foundations::{Label, Selector};
use typst::introspection::Introspector;
use typst::utils::PicoStr;
use typst_layout::PagedDocument;
use typst_svg::SvgOptions;
use world::Project;

/// The pages of a compiled document as SVG, one string each; or what the compiler said.
pub type Compiled = Result<Vec<String>, Vec<Diagnostic>>;

/// The files and fonts a document is compiled from, and the last document compiled.
pub struct Typesetter {
    project: Project,
    document: Option<PagedDocument>,
}

impl Typesetter {
    /// A typesetter with no files or fonts, whose markup is evaluated in `library`.
    #[must_use]
    pub fn new(library: Library) -> Typesetter {
        Typesetter {
            project: Project::new(library),
            document: None,
        }
    }

    /// Adds the faces of a TTF, OTF or collection file; answers how many it held, so zero means the bytes were no font.
    pub fn add_font(&mut self, data: Vec<u8>) -> usize {
        self.project.add_font(data)
    }

    /// Sets the file at `path`, which starts with `/`; a later set of the same path replaces it.
    pub fn set_file(&mut self, path: &str, text: &str) -> Result<(), String> {
        self.project.set(path, text)
    }

    /// Drops the file at `path`; answers whether there was one.
    pub fn remove(&mut self, path: &str) -> Result<bool, String> {
        self.project.remove(path)
    }

    /// Compiles the file at `main`. The document stays for [`Typesetter::metadata`] until the next compile.
    pub fn compile(&mut self, main: &str) -> Compiled {
        self.paged(main, |document| {
            document
                .pages()
                .iter()
                .map(|page| {
                    text::over(
                        &typst_svg::svg(page, &SvgOptions::default()),
                        &text::layer(page),
                    )
                })
                .collect()
        })
    }

    /// Compiles the file at `main`, keeps the document, and answers what `pages` makes of it.
    fn paged<P>(
        &mut self,
        main: &str,
        pages: impl FnOnce(&PagedDocument) -> P,
    ) -> Result<P, Vec<Diagnostic>> {
        self.document = None;
        let world = self
            .project
            .world(main)
            .map_err(|e| vec![Diagnostic::error(e)])?;
        let warned = typst::compile::<PagedDocument>(&world);
        let compiled = match warned.output {
            Ok(document) => {
                let pages = pages(&document);
                self.document = Some(document);
                Ok(pages)
            }
            Err(errors) => Err(warned
                .warnings
                .iter()
                .chain(errors.iter())
                .map(|diagnostic| Diagnostic::of(&world, diagnostic))
                .collect()),
        };
        typst::comemo::evict(10);
        compiled
    }

    /// The `value` of each `metadata` labelled `label` in the last document, in the document's order, as a JSON array.
    pub fn metadata(&self, label: &str) -> Result<String, String> {
        let document = self
            .document
            .as_ref()
            .ok_or("no document has been compiled")?;
        let label = Label::new(PicoStr::intern(label)).ok_or("the label is empty")?;
        let values = document
            .introspector()
            .query(&Selector::Label(label))
            .iter()
            .map(|element| element.field_by_name("value").map_err(|e| e.to_string()))
            .collect::<Result<Vec<_>, _>>()?;
        serde_json::to_string(&values).map_err(|e| e.to_string())
    }
}

#[cfg(target_arch = "wasm32")]
mod export {
    use wasm_bindgen::prelude::*;

    /// [`crate::Typesetter`] for JavaScript: a failure is an exception that says what the compiler said.
    #[wasm_bindgen]
    pub struct Typesetter(crate::Typesetter);

    #[wasm_bindgen]
    impl Typesetter {
        #[wasm_bindgen(constructor)]
        #[must_use]
        #[allow(clippy::new_without_default)] // a JavaScript constructor, not a Rust API
        pub fn new() -> Typesetter {
            Typesetter(crate::Typesetter::new(crate::Library::Open))
        }

        /// A typesetter for markup whose author is not trusted: its library has no `html` and no `plugin`.
        #[must_use]
        pub fn closed() -> Typesetter {
            Typesetter(crate::Typesetter::new(crate::Library::Closed))
        }

        pub fn add_font(&mut self, data: Vec<u8>) -> usize {
            self.0.add_font(data)
        }

        pub fn set_file(&mut self, path: &str, text: &str) -> Result<(), String> {
            self.0.set_file(path, text)
        }

        pub fn remove(&mut self, path: &str) -> Result<bool, String> {
            self.0.remove(path)
        }

        pub fn compile(&mut self, main: &str) -> Result<Vec<String>, String> {
            self.0.compile(main).map_err(|d| crate::lines(&d))
        }

        pub fn metadata(&self, label: &str) -> Result<String, String> {
            self.0.metadata(label)
        }

        /// The document as `{html, diagnostics}` JSON: a document that does not compile is `html: null` and its diagnostics,
        /// not an exception.
        #[cfg(feature = "html")]
        pub fn compile_html(&mut self, main: &str) -> Result<String, String> {
            crate::answer(self.0.compile_html(main))
        }

        /// The spans of `source` by syntax, as a JSON array of `{from, to, tag}`, UTF-16, sorted and not overlapping.
        #[cfg(feature = "ide")]
        pub fn highlight(source: &str) -> Result<String, String> {
            serde_json::to_string(&crate::highlight(source)).map_err(|e| e.to_string())
        }

        /// What could go at `cursor` (UTF-16) in the file at `path`: `{from, items}` as JSON, or `null`.
        #[cfg(feature = "ide")]
        pub fn complete(
            &self,
            path: &str,
            cursor: usize,
            explicit: bool,
        ) -> Result<String, String> {
            crate::json(&self.0.complete(path, cursor, explicit)?)
        }

        /// What is under `cursor` (UTF-16) in the file at `path`: `{kind, text}` as JSON, or `null`.
        #[cfg(feature = "ide")]
        pub fn hover(&self, path: &str, cursor: usize) -> Result<String, String> {
            crate::json(&self.0.hover(path, cursor)?)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_diagnostic_places_its_range_in_utf16_units() {
        // `é` is two bytes and one unit, so `nope` is bytes 4 to 8 and units 3 to 7.
        let mut typesetter = Typesetter::new(Library::Open);
        typesetter.set_file("/main.typ", "é #nope").expect("a path");
        let Err(diagnostics) = typesetter.compile("/main.typ") else {
            panic!("an unknown name compiled")
        };
        let place = diagnostics
            .iter()
            .find_map(|d| d.place.clone())
            .expect("the error has a place");
        assert_eq!(
            place,
            Place {
                file: "/main.typ".to_owned(),
                from: 3,
                to: 7,
                line: 1,
                column: 4
            }
        );
        assert_eq!(
            lines(&diagnostics),
            "/main.typ:1:4: error: unknown variable: nope"
        );
    }
}
