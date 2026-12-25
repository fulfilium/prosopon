//! A document as pixels, for a program that has a window and no browser: the pages that [`Typesetter::compile`] gives as
//! SVG, drawn at a number of pixels for each point.

use typst::utils::Scalar;
use typst_layout::PagedDocument;
use typst_render::RenderOptions;

use crate::{Diagnostic, Typesetter};

/// One page, row by row from its top left. Each pixel is red, green, blue and alpha, the colours multiplied by the alpha
/// already.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pixels {
    wide: usize,
    rgba: Vec<[u8; 4]>,
}

impl Pixels {
    /// The pixels of a row, which are at least one.
    #[must_use]
    pub fn wide(&self) -> usize {
        self.wide
    }

    /// The rows, of which there is at least one.
    pub fn rows(&self) -> std::slice::ChunksExact<'_, [u8; 4]> {
        self.rgba.chunks_exact(self.wide)
    }
}

fn pages(document: &PagedDocument, per_point: f32) -> Vec<Pixels> {
    let options = RenderOptions {
        pixel_per_pt: Scalar::new(f64::from(per_point)),
        ..RenderOptions::default()
    };
    let page = |page| {
        let drawn = typst_render::render(page, &options);
        Pixels {
            wide: drawn.width() as usize,
            rgba: drawn.data().as_chunks().0.to_vec(),
        }
    };
    document.pages().iter().map(page).collect()
}

impl Typesetter {
    /// Compiles the file at `main`, as [`Typesetter::compile`] does, and draws its pages with `per_point` pixels for each
    /// point. A page is transparent where nothing is drawn when its document says `#set page(fill: none)`.
    pub fn draw(&mut self, main: &str, per_point: f32) -> Result<Vec<Pixels>, Vec<Diagnostic>> {
        self.paged(main, |document| Ok(pages(document, per_point)))
            .map(|(pages, _warnings)| pages)
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;
    use crate::Library;

    proptest! {
        /// A page has its size times the pixels of a point, and a square on it is that colour inside its edges and nothing
        /// outside. A page in between changes no pixel, so a memo may answer for one that was drawn.
        #[test]
        fn a_page_is_its_points_in_pixels(wide in 2u32..60, high in 2u32..60, side in 1u32..20, per_point in 1u8..4) {
            let page = |side: u32| format!(
                "#set page(width: {wide}pt, height: {high}pt, margin: 0pt, fill: none)\n#place(square(size: {side}pt, fill: rgb(\"#1f4fd8\")))"
            );
            let mut typesetter = Typesetter::new(Library::Closed);
            let mut draw = |side| {
                typesetter.set_file("/main.typ", &page(side)).expect("a path");
                typesetter.draw("/main.typ", f32::from(per_point)).expect("the page compiles")
            };
            let pages = draw(side);
            draw(side + 1);
            prop_assert_eq!(&draw(side), &pages);
            let [page] = &pages[..] else { panic!("{} pages", pages.len()) };
            let of = |points: u32| (points * u32::from(per_point)) as usize;
            prop_assert_eq!((page.wide(), page.rows().len()), (of(wide), of(high)));
            for (y, row) in page.rows().enumerate() {
                for (x, &pixel) in row.iter().enumerate() {
                    let inside = x < of(side) && y < of(side);
                    prop_assert_eq!(pixel, if inside { [0x1f, 0x4f, 0xd8, 0xff] } else { [0; 4] }, "{} {}", x, y);
                }
            }
        }
    }
}
