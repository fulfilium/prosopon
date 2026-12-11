//! Typst for the page, with only what a page that lays out a document needs: the compiler for paged documents and its SVG
//! export. The fonts and the files the document reads come from the page; nothing is read from a disk, a network or a
//! clock (`datetime.today()` is `none`), and no package is available.
//!
//! The module's use is the framework's `typeset.ts`: it sets the document's files, adds the fonts, compiles, and takes the
//! pages as SVG and the values of the `metadata` a label names as JSON.

mod text;
mod world;

use typst::foundations::{Label, Selector};
use typst::introspection::Introspector;
use typst::utils::PicoStr;
use typst_layout::PagedDocument;
use typst_svg::SvgOptions;
use world::Project;

/// The pages of a compiled document as SVG, one string each; or what the compiler said, as `path:line:column: severity:
/// message` lines.
pub type Compiled = Result<Vec<String>, String>;

/// The files and fonts a document is compiled from, and the last document compiled.
#[derive(Default)]
pub struct Typesetter {
    project: Project,
    document: Option<PagedDocument>,
}

impl Typesetter {
    /// Adds the faces of a TTF, OTF or collection file; answers how many it held, so zero means the bytes were no font.
    pub fn add_font(&mut self, data: Vec<u8>) -> usize {
        self.project.add_font(data)
    }

    /// Sets the file at `path`, which starts with `/`; a later set of the same path replaces it.
    pub fn set_file(&mut self, path: &str, text: &str) -> Result<(), String> {
        self.project.set(path, text)
    }

    /// Compiles the file at `main`. The document stays for [`Typesetter::metadata`] until the next compile.
    pub fn compile(&mut self, main: &str) -> Compiled {
        self.document = None;
        let world = self.project.world(main)?;
        let warned = typst::compile::<PagedDocument>(&world);
        let compiled = match warned.output {
            Ok(document) => {
                let pages = document
                    .pages()
                    .iter()
                    .map(|page| {
                        text::over(
                            &typst_svg::svg(page, &SvgOptions::default()),
                            &text::layer(page),
                        )
                    })
                    .collect();
                self.document = Some(document);
                Ok(pages)
            }
            Err(errors) => Err(warned
                .warnings
                .iter()
                .chain(errors.iter())
                .map(|diagnostic| world::describe(&world, diagnostic))
                .collect::<Vec<_>>()
                .join("\n")),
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
            Typesetter(crate::Typesetter::default())
        }

        pub fn add_font(&mut self, data: Vec<u8>) -> usize {
            self.0.add_font(data)
        }

        pub fn set_file(&mut self, path: &str, text: &str) -> Result<(), String> {
            self.0.set_file(path, text)
        }

        pub fn compile(&mut self, main: &str) -> Result<Vec<String>, String> {
            self.0.compile(main)
        }

        pub fn metadata(&self, label: &str) -> Result<String, String> {
            self.0.metadata(label)
        }
    }
}
