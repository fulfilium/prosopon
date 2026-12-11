//! The standard library a project's markup is evaluated in.

use typst::LibraryExt;
use typst::foundations::{Binding, Module, Scope};

/// What the markup of a project may name. It is chosen when the [`crate::Typesetter`] is made and does not change.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Library {
    /// For markup whose author is not trusted: the standard library without `html`, which spells any element and attribute,
    /// and without `plugin`, which runs WebAssembly. No name reaches either, `eval` included.
    Closed,
    /// For the application's own markup: the standard library, with `html` where the `html` feature is on.
    Open,
}

/// The names the closed library does not have.
const WITHHELD: [&str; 2] = ["html", "plugin"];

fn open() -> typst::Library {
    let builder = typst::Library::builder();
    #[cfg(feature = "html")]
    let builder = builder.with_features([typst::Feature::Html].into_iter().collect());
    builder.build()
}

impl Library {
    pub(crate) fn build(self) -> typst::Library {
        let mut library = open();
        match self {
            Library::Open => {}
            Library::Closed => {
                // The names are taken out of the global scope and out of `std`, which is the same module: `std.html` and
                // what `eval` reads are then as absent as `html`.
                let mut scope = Scope::new();
                for (name, binding) in library.global.scope().iter() {
                    if !WITHHELD.contains(&name.as_str()) {
                        scope.bind(name.clone(), binding.clone());
                    }
                }
                library.global = Module::new("global", scope);
                library.std = Binding::detached(library.global.clone());
            }
        }
        library
    }
}

#[cfg(test)]
mod tests {
    use crate::{Diagnostic, Typesetter};

    use super::Library;

    fn compiled(library: Library, markup: &str) -> Result<usize, Vec<Diagnostic>> {
        let mut typesetter = Typesetter::new(library);
        typesetter.set_file("/main.typ", markup).expect("a path");
        typesetter.compile("/main.typ").map(|pages| pages.len())
    }

    /// Whether the compiler said that a name is not there: as a variable, or as a field of `std`.
    fn absent(diagnostics: &[Diagnostic]) -> bool {
        diagnostics.iter().any(|d| {
            d.message.starts_with("unknown variable") || d.message.contains("does not contain")
        })
    }

    /// The law: markup that reaches `html` or `plugin`, by name, through `std` or through `eval`, is refused by the closed
    /// library as a name that is not there, and the open library does not refuse it for that.
    #[test]
    fn the_closed_library_has_no_html_or_plugin_under_any_name() {
        let reaches = [
            "#plugin(bytes(()))",
            "#std.plugin(bytes(()))",
            "#eval(\"plugin\")",
            "#eval(\"std.plugin\")",
            #[cfg(feature = "html")]
            "#html.elem(\"script\")[x]",
            #[cfg(feature = "html")]
            "#std.html.elem(\"script\")[x]",
            #[cfg(feature = "html")]
            "#eval(\"html.elem(\\\"script\\\")[x]\")",
            #[cfg(feature = "html")]
            "#eval(\"std.html\")",
        ];
        for markup in reaches {
            let refused = compiled(Library::Closed, markup).expect_err(markup);
            assert!(absent(&refused), "{markup}: {refused:?}");
            if let Err(opened) = compiled(Library::Open, markup) {
                assert!(!absent(&opened), "{markup}: {opened:?}");
            }
        }
    }

    #[test]
    fn the_closed_library_compiles_what_names_neither() {
        let page = "= A page\n\nWith *strong* text and #link(\"https://example.test\")[a link].";
        assert_eq!(compiled(Library::Closed, page), Ok(1));
        assert_eq!(compiled(Library::Open, page), Ok(1));
    }
}
