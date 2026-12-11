//! The words of a page, as invisible text over its drawing. The drawing is outlines, which carry no text; this layer is
//! what a search of the page finds, what a screen reader reads and what select-all copies. It takes no pointer events, so
//! a link under a word still takes the click.

use std::fmt::Write;

use typst::layout::{Frame, FrameItem, Transform};
use typst_layout::Page;

/// One `<text>` for each run of the page's text, placed where the drawing puts its glyphs and stretched to their width.
pub fn layer(page: &Page) -> String {
    let mut layer =
        String::from(r#"<g fill="transparent" pointer-events="none" style="white-space:pre">"#);
    runs(&mut layer, &page.frame, Transform::identity());
    layer.push_str("</g>");
    layer
}

fn runs(layer: &mut String, frame: &Frame, at: Transform) {
    for (position, item) in frame.items() {
        let at = at.pre_concat(Transform::translate(position.x, position.y));
        match item {
            FrameItem::Group(group) => runs(layer, &group.frame, at.pre_concat(group.transform)),
            FrameItem::Text(text) => {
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
            }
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
