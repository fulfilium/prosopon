//! What a compilation sees: the files and fonts the page handed over, and nothing else.

use std::collections::HashMap;
use std::sync::OnceLock;

use typst::diag::{FileError, FileResult, Severity, SourceDiagnostic};
use typst::foundations::{Bytes, Datetime, Duration};
use typst::syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt, World, WorldExt};

/// A file: its bytes, and its parse once a compilation asked for one (a JSON file is never parsed as Typst).
struct File {
    text: String,
    source: OnceLock<Source>,
}

/// The files and fonts, which outlive the compilations made from them.
pub struct Project {
    library: LazyHash<Library>,
    fonts: Vec<Font>,
    book: LazyHash<FontBook>,
    files: HashMap<FileId, File>,
}

impl Default for Project {
    fn default() -> Project {
        Project {
            library: LazyHash::new(Library::default()),
            fonts: Vec::new(),
            book: LazyHash::new(FontBook::new()),
            files: HashMap::new(),
        }
    }
}

fn id_of(path: &str) -> Result<FileId, String> {
    let path = VirtualPath::new(path).map_err(|e| format!("{path:?}: {e:?}"))?;
    Ok(RootedPath::new(VirtualRoot::Project, path).intern())
}

impl Project {
    pub fn add_font(&mut self, data: Vec<u8>) -> usize {
        let before = self.fonts.len();
        self.fonts.extend(Font::iter(Bytes::new(data)));
        self.book = LazyHash::new(FontBook::from_fonts(&self.fonts));
        self.fonts.len() - before
    }

    pub fn set(&mut self, path: &str, text: &str) -> Result<(), String> {
        self.files.insert(
            id_of(path)?,
            File {
                text: text.to_owned(),
                source: OnceLock::new(),
            },
        );
        Ok(())
    }

    /// The world that compiles the file at `main`.
    pub fn world(&self, main: &str) -> Result<Compilation<'_>, String> {
        let main = id_of(main)?;
        if self.files.contains_key(&main) {
            Ok(Compilation {
                project: self,
                main,
            })
        } else {
            Err(format!("{main:?} is not set"))
        }
    }
}

pub struct Compilation<'a> {
    project: &'a Project,
    main: FileId,
}

impl Compilation<'_> {
    fn file(&self, id: FileId) -> FileResult<&File> {
        self.project
            .files
            .get(&id)
            .ok_or_else(|| FileError::NotFound(id.get().vpath().get_without_slash().into()))
    }
}

impl World for Compilation<'_> {
    fn library(&self) -> &LazyHash<Library> {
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

/// A diagnostic as `path:line:column: severity: message`, the line and column from 1, the path and position left out where
/// the diagnostic is about no file.
pub fn describe(world: &Compilation<'_>, diagnostic: &SourceDiagnostic) -> String {
    let severity = match diagnostic.severity {
        Severity::Error => "error",
        Severity::Warning => "warning",
    };
    let place = diagnostic.span.id().and_then(|id| {
        let source = world.source(id).ok()?;
        let start = world.range(diagnostic.span)?.start;
        let (line, column) = source.lines().byte_to_line_column(start)?;
        Some(format!(
            "{}:{}:{}: ",
            id.get().vpath().get_without_slash(),
            line + 1,
            column + 1
        ))
    });
    format!(
        "{}{severity}: {}",
        place.unwrap_or_default(),
        diagnostic.message
    )
}
