//! The words of a page, as invisible text over its drawing. The drawing is outlines, which carry no text; this layer is
//! what a search of the page finds, what a screen reader reads and what select-all copies. It takes no pointer events, so
//! a link under a word still takes the click.

#[cfg(feature = "pdf")]
use std::collections::BTreeSet;
use std::fmt::Write;

use typst::layout::{Frame, FrameItem, Transform};
use typst::text::TextItem;
use typst_layout::Page;
#[cfg(feature = "pdf")]
use typst_layout::PagedDocument;

/// One `<text>` for each run of the page's text, placed where the drawing puts its glyphs and stretched to their width.
pub fn layer(page: &Page) -> String {
    let mut layer =
        String::from(r#"<g fill="transparent" pointer-events="none" style="white-space:pre">"#);
    each_run(&page.frame, Transform::identity(), &mut |text, at| {
        let (sx, ky, kx, sy) = (at.sx.get(), at.ky.get(), at.kx.get(), at.sy.get());
        let width = text.width().to_pt();
        // Writing to a `String` does not fail.
        let _ = write!(
            layer,
            r#"<text transform="matrix({sx} {ky} {kx} {sy} {} {})" font-size="{}" textLength="{width}" lengthAdjust="spacingAndGlyphs">{}</text>"#,
            at.tx.to_pt(),
            at.ty.to_pt(),
            text.size.to_pt(),
            escaped(&text.text),
        );
    });
    layer.push_str("</g>");
    layer
}

/// The characters the pages draw with a font's glyph 0, which is its empty box for a character it does not have.
#[cfg(feature = "pdf")]
pub fn undrawn(document: &PagedDocument) -> BTreeSet<char> {
    let mut undrawn = BTreeSet::new();
    for page in document.pages() {
        each_run(&page.frame, Transform::identity(), &mut |text, _| {
            let boxes = text.glyphs.iter().filter(|glyph| glyph.id == 0);
            undrawn.extend(boxes.flat_map(|glyph| text.text[glyph.range()].chars()));
        });
    }
    undrawn
}

/// Gives `run` each run of text in `frame`, in the order drawn, and where it stands when the frame stands at `at`.
fn each_run(frame: &Frame, at: Transform, run: &mut impl FnMut(&TextItem, Transform)) {
    for (position, item) in frame.items() {
        let at = at.pre_concat(Transform::translate(position.x, position.y));
        match item {
            FrameItem::Group(group) => {
                each_run(&group.frame, at.pre_concat(group.transform), run);
            }
            FrameItem::Text(text) => run(text, at),
            FrameItem::Shape(..)
            | FrameItem::Image(..)
            | FrameItem::Link(..)
            | FrameItem::Tag(_) => {}
        }
    }
}

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// `svg`, a page's drawing, with `layer` as its last element.
pub fn over(svg: &str, layer: &str) -> String {
    let open = svg
        .strip_suffix("</svg>")
        .expect("typst-svg ends every page with </svg>");
    format!("{open}{layer}</svg>")
}
