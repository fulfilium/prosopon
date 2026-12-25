//! What a compilation sees: the files and fonts the page handed over, and nothing else.

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::str::FromStr;
use std::sync::OnceLock;

use typst::World;
use typst::diag::{FileError, FileResult, SourceDiagnostic, SourceResult};
use typst::foundations::{Bytes, Datetime, Duration, Output};
use typst::syntax::package::PackageSpec;
use typst::syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;

use crate::{Diagnostic, Library};

/// A file: its bytes, and its parse once a compilation asked for one (a JSON file is never parsed as Typst).
struct File {
    text: String,
    source: OnceLock<Source>,
}

/// The files and fonts, which outlive the compilations made from them.
pub struct Project {
    library: LazyHash<typst::Library>,
    fonts: Vec<Font>,
    book: LazyHash<FontBook>,
    files: HashMap<FileId, File>,
}

impl Project {
    pub fn new(library: Library) -> Project {
        Project {
            library: LazyHash::new(library.build()),
            fonts: Vec::new(),
            book: LazyHash::new(FontBook::new()),
            files: HashMap::new(),
        }
    }
}

/// The file a key names: `/path` in the project, or `@namespace/name:version/path` inside a package.
fn id_of(key: &str) -> Result<FileId, String> {
    let (root, path) = if key.starts_with('@') {
        let slash = key
            .find(':')
            .and_then(|colon| key[colon..].find('/').map(|at| colon + at))
            .ok_or_else(|| format!("{key:?}: a package file is @namespace/name:version/path"))?;
        let spec = PackageSpec::from_str(&key[..slash]).map_err(|e| format!("{key:?}: {e}"))?;
        (VirtualRoot::Package(spec), &key[slash..])
    } else {
        (VirtualRoot::Project, key)
    };
    let path = VirtualPath::new(path).map_err(|e| format!("{key:?}: {e:?}"))?;
    Ok(RootedPath::new(root, path).intern())
}

/// The key a file is set under, which [`id_of`] reads back.
pub(crate) fn key_of(id: FileId) -> String {
    let path = id.get();
    let vpath = path.vpath().get_with_slash();
    match path.root() {
        VirtualRoot::Package(spec) => format!("{spec}{vpath}"),
        VirtualRoot::Project => vpath.to_owned(),
    }
}

impl Project {
    pub fn add_font(&mut self, data: Vec<u8>) -> usize {
        let before = self.fonts.len();
        self.fonts.extend(Font::iter(Bytes::new(data)));
        self.book = LazyHash::new(FontBook::from_fonts(&self.fonts));
        self.fonts.len() - before
    }

    /// Sets a file. The same text again changes nothing, so what was memoised from the file still holds; new text over a file
    /// that was parsed is an edit of the parse.
    pub fn set(&mut self, path: &str, text: &str) -> Result<(), String> {
        match self.files.entry(id_of(path)?) {
            Entry::Occupied(mut held) => {
                let file = held.get_mut();
                if file.text != text {
                    text.clone_into(&mut file.text);
                    if let Some(source) = file.source.get_mut() {
                        source.replace(text);
                    }
                }
            }
            Entry::Vacant(free) => {
                free.insert(File {
                    text: text.to_owned(),
                    source: OnceLock::new(),
                });
            }
        }
        Ok(())
    }

    /// Drops a file; answers whether there was one.
    pub fn remove(&mut self, path: &str) -> Result<bool, String> {
        Ok(self.files.remove(&id_of(path)?).is_some())
    }

    /// The world that compiles the file at `main`.
    pub fn world(&self, main: &str) -> Result<Compilation<'_>, String> {
        Ok(Compilation {
            project: self,
            main: id_of(main)?,
        })
    }

    /// Compiles the file at `main` to a `D` and answers what `export` makes of it, with the compiler's warnings. Where the
    /// compile or the export fails, the diagnostics are the warnings and then the errors.
    pub fn compile<D: Output, T>(
        &self,
        main: &str,
        export: impl FnOnce(D) -> SourceResult<T>,
    ) -> Result<(T, Vec<Diagnostic>), Vec<Diagnostic>> {
        let world = self.world(main).map_err(|e| vec![Diagnostic::error(e)])?;
        let warned = typst::compile::<D>(&world);
        let said = |diagnostic: &SourceDiagnostic| Diagnostic::of(&world, diagnostic);
        let mut diagnostics: Vec<_> = warned.warnings.iter().map(said).collect();
        let compiled = match warned.output.and_then(export) {
            Ok(made) => Ok((made, diagnostics)),
            Err(errors) => {
                diagnostics.extend(errors.iter().map(said));
                Err(diagnostics)
            }
        };
        typst::comemo::evict(10);
        compiled
    }
}

pub struct Compilation<'a> {
    project: &'a Project,
    main: FileId,
}

impl Compilation<'_> {
    /// The text of a file the project holds.
    pub fn text(&self, id: FileId) -> Option<&str> {
        self.project.files.get(&id).map(|file| file.text.as_str())
    }

    fn file(&self, id: FileId) -> FileResult<&File> {
        self.project
            .files
            .get(&id)
            .ok_or_else(|| FileError::NotFound(id.get().vpath().get_without_slash().into()))
    }
}

impl World for Compilation<'_> {
    fn library(&self) -> &LazyHash<typst::Library> {
        &self.project.library
    }

    fn book(&self) -> &LazyHash<FontBook> {
        &self.project.book
    }

    fn main(&self) -> FileId {
        self.main
    }

    fn source(&self, id: FileId) -> FileResult<Source> {
        let file = self.file(id)?;
        Ok(file
            .source
            .get_or_init(|| Source::new(id, file.text.clone()))
            .clone())
    }

    fn file(&self, id: FileId) -> FileResult<Bytes> {
        Ok(Bytes::from_string(self.file(id)?.text.clone()))
    }

    fn font(&self, index: usize) -> Option<Font> {
        self.project.fonts.get(index).cloned()
    }

    fn today(&self, _offset: Option<Duration>) -> Option<Datetime> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_round_trip() {
        for key in ["/main.typ", "/data.json", "@local/ada-design:0.1.0/lib.typ"] {
            assert_eq!(key_of(id_of(key).expect("a key")), key);
        }
    }
}
