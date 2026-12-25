//! A document as one PDF file, to keep or to print: the pages that [`Typesetter::compile`] gives as SVG.

use std::collections::BTreeSet;

use typst_pdf::PdfOptions;

use crate::{Diagnostic, Typesetter, text};

/// A document as a PDF file.
pub struct Pdf {
    pub bytes: Vec<u8>,
    pub pages: usize,
    /// The grapheme clusters (a letter with the marks written on it) of each run of the text that are drawn, in whole or
    /// in part, as an empty box: where no font the text may use holds a character, Typst boxes it with what it shapes it
    /// with, such as its marks or the rest of its ligature. A change of style or script can end a run inside a letter.
    /// Typst needs a font to draw the box with: Libertinus Serif among the fonts gives it one, unless the source turns
    /// `fallback` off or limits a font with `covers`. Without one it can leave a letter out of the page, and the letter
    /// is not here either. The text inside a picture or a tiling is not looked at.
    pub undrawn: BTreeSet<String>,
    pub warnings: Vec<Diagnostic>,
}

impl Typesetter {
    /// Compiles the file at `main` to one PDF. Within one build of the program, the bytes are a function of the files,
    /// the fonts in the order they were added, the library and `main`: the file holds the date
    /// `#set document(date: ..)` gives, and none otherwise. Another version of Typst or of its PDF writer may write
    /// other bytes.
    pub fn compile_pdf(&mut self, main: &str) -> Result<Pdf, Vec<Diagnostic>> {
        let ((bytes, pages, undrawn), warnings) = self.paged(main, |document| {
            let bytes = typst_pdf::pdf(document, &PdfOptions::default())?;
            Ok((bytes, document.pages().len(), text::undrawn(document)))
        })?;
        Ok(Pdf {
            bytes,
            pages,
            undrawn,
            warnings,
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::{Library, Typesetter};

    fn typesetter() -> Typesetter {
        let mut typesetter = Typesetter::new(Library::Closed);
        for font in typst_assets::fonts() {
            typesetter.add_font(font.to_vec());
        }
        typesetter
    }

    #[test]
    fn a_page_has_the_same_bytes_after_another_page() {
        let mut typesetter = typesetter();
        let mut pdf = |page: &str| {
            typesetter.set_file("/main.typ", page).expect("a path");
            typesetter.compile_pdf("/main.typ").expect("it compiles")
        };
        let letter = "Dear Ada, *here* is the sum: $ x^2 $\n#pagebreak()\n#link(\"https://example.test\")[more]";
        let first = pdf(letter);
        pdf("Dear Grace,");
        let again = pdf(letter);
        assert!(first.bytes.starts_with(b"%PDF-"));
        assert_eq!(first.pages, 2);
        assert!(first.bytes == again.bytes, "the bytes differ");
    }

    #[test]
    fn a_letter_that_no_font_holds_is_named() {
        let mut typesetter = typesetter();
        typesetter
            .set_file("/main.typ", "né 日 #box[本] é日")
            .expect("a path");
        let pdf = typesetter.compile_pdf("/main.typ").expect("it compiles");
        assert_eq!(pdf.undrawn, ["日", "本"].map(String::from).into());
    }

    #[test]
    fn a_mark_that_no_font_holds_is_named_with_its_digit() {
        let mut typesetter = typesetter();
        typesetter
            .set_file("/main.typ", "1\u{670} and 1")
            .expect("a path");
        let pdf = typesetter.compile_pdf("/main.typ").expect("it compiles");
        assert_eq!(pdf.undrawn, ["1\u{670}"].map(String::from).into());
    }
}
