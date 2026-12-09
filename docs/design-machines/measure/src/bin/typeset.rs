//! Typst as a library in this process: the first compile of a small control page, a recompile after one decided
//! value changes (each value new, so Typst's memo cannot answer from an earlier compile), the regions the page names, and drawing the page to a pixel buffer.

use std::fmt::Write;
use std::time::{Duration, Instant};

use typst::diag::{FileError, FileResult};
use typst::foundations::{Bytes, Datetime, Label, Selector, Value};
use typst::introspection::{Introspector, MetadataElem};
use typst::syntax::{FileId, Source};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt, World};
use typst_layout::PagedDocument;
use typst_render::RenderOptions;

/// The looper's control page: one row a loop, each with a named region a press lands in.
fn page(loops: u32, bar: u32) -> String {
    let rows = (1..=loops).fold(String::new(), |mut rows, n| {
        let _ = writeln!(
            rows,
            "  [Loop {n}], region(\"mute-{n}\")[mute], region(\"clear-{n}\")[clear],"
        );
        rows
    });
    format!(
        r#"#set page(width: 320pt, height: auto, margin: 12pt)
#set text(font: "Libertinus Serif", size: 11pt)
#let region(name, body) = box(inset: 4pt, stroke: 0.5pt, context {{
  let p = here().position()
  [#metadata((name: name, x: p.x.pt(), y: p.y.pt(), w: measure(body).width.pt(), h: measure(body).height.pt())) <region>]
  body
}})
= Looper
Bar {bar} #h(1fr) #region("record")[record] #region("stop")[stop]
#table(columns: (1fr, auto, auto),
{rows})
"#
    )
}

struct Desk {
    library: LazyHash<Library>,
    book: LazyHash<FontBook>,
    fonts: Vec<Font>,
    main: Source,
}

impl World for Desk {
    fn library(&self) -> &LazyHash<Library> {
        &self.library
    }
    fn book(&self) -> &LazyHash<FontBook> {
        &self.book
    }
    fn main(&self) -> FileId {
        self.main.id()
    }
    fn source(&self, id: FileId) -> FileResult<Source> {
        if id == self.main.id() {
            Ok(self.main.clone())
        } else {
            Err(FileError::AccessDenied)
        }
    }
    fn file(&self, id: FileId) -> FileResult<Bytes> {
        self.source(id)
            .map(|s| Bytes::from_string(s.text().to_owned()))
    }
    fn font(&self, index: usize) -> Option<Font> {
        self.fonts.get(index).cloned()
    }
    fn today(&self, _: Option<typst::foundations::Duration>) -> Option<Datetime> {
        None
    }
}

fn compiled(desk: &Desk) -> PagedDocument {
    let warned = typst::compile::<PagedDocument>(desk);
    match warned.output {
        Ok(document) => document,
        Err(errors) => panic!("the control page does not compile: {errors:?}"),
    }
}

fn median(mut xs: Vec<Duration>) -> Duration {
    xs.sort();
    xs[xs.len() / 2]
}

fn ms(d: Duration) -> String {
    format!("{:.2} ms", d.as_secs_f64() * 1e3)
}

fn main() {
    let start = Instant::now();
    let fonts: Vec<Font> = typst_assets::fonts()
        .flat_map(|data| Font::iter(Bytes::new(data)))
        .collect();
    let mut desk = Desk {
        library: LazyHash::new(Library::default()),
        book: LazyHash::new(FontBook::from_fonts(&fonts)),
        fonts,
        main: Source::detached(page(4, 1)),
    };
    let ready = start.elapsed();

    let start = Instant::now();
    let document = compiled(&desk);
    let first = start.elapsed();

    let mut same = Vec::new();
    let mut changed = Vec::new();
    let mut grown = Vec::new();
    for round in 0..21 {
        let start = Instant::now();
        compiled(&desk);
        same.push(start.elapsed());

        desk.main.replace(&page(4, 2 + round));
        let start = Instant::now();
        compiled(&desk);
        changed.push(start.elapsed());

        desk.main.replace(&page(5 + round % 2, 100 + round));
        let start = Instant::now();
        compiled(&desk);
        grown.push(start.elapsed());
    }

    let label = Label::new(typst::utils::PicoStr::intern("region")).expect("a label of letters");
    let regions = document.introspector().query(&Selector::Label(label));
    let named: Vec<String> = regions
        .iter()
        .filter_map(|c| c.to_packed::<MetadataElem>())
        .filter_map(|m| match &m.value {
            Value::Dict(d) => Some(format!(
                "{}",
                d.get("name").ok()?.clone().display().plain_text()
            )),
            _ => None,
        })
        .collect();

    let page = &document.pages()[0];
    let options = RenderOptions {
        pixel_per_pt: 2.0.into(),
        ..RenderOptions::default()
    };
    let mut drawn = Vec::new();
    let mut pixmap = typst_render::render(page, &options);
    for _ in 0..21 {
        let start = Instant::now();
        pixmap = typst_render::render(page, &options);
        drawn.push(start.elapsed());
    }

    println!("fonts and library: {}", ms(ready));
    println!("first compile: {}", ms(first));
    println!(
        "recompile, nothing changed: {} (median of 21)",
        ms(median(same))
    );
    println!(
        "recompile, the bar changed: {} (median of 21)",
        ms(median(changed))
    );
    println!(
        "recompile, a loop row added or removed: {} (median of 21)",
        ms(median(grown))
    );
    println!(
        "draw to {}x{} pixels at 2 px/pt: {} (median of 21)",
        pixmap.width(),
        pixmap.height(),
        ms(median(drawn))
    );
    println!("regions named on the page: {}", named.join(", "));
}
