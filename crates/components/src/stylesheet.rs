//! The style sheet of the parts, as a page is served it. `components.css` beside this file is written in the plain words
//! that the parts are written in. What is served has the library's name in place of each word that a page could use too:
//! a class, a keyframe, a container, and a custom property that a part sets for itself. A property that the sheet only
//! reads, or gives a value on the root, is the page's to set and keeps its name.

use std::collections::BTreeSet;

use partnames::part::LIBRARY;

/// The style sheet that a page links after `tokens.css`.
#[must_use]
pub fn components_css() -> String {
    named(include_str!("components.css"))
}

fn named(css: &str) -> String {
    let pieces = pieces(css);
    let owned = owned(&pieces);
    let mut before = "";
    let mut out = String::from(
        "/* Written from `crates/components/src/components.css`; do not edit. A page links this file after `tokens.css`. */\n",
    );
    for piece in pieces {
        match piece.strip_prefix("--") {
            Some(word) if owned.contains(piece) => {
                out.push_str("--");
                out.push_str(&LIBRARY.of(word));
            }
            None if owned.contains(piece) || (before == "." && starts_a_word(piece)) => {
                out.push_str(&LIBRARY.of(piece));
            }
            Some(_) | None => out.push_str(piece),
        }
        before = piece;
    }
    out
}

/// The keyframes, the containers and the properties of a part that the sheet declares.
fn owned<'a>(pieces: &[&'a str]) -> BTreeSet<&'a str> {
    let code: Vec<&str> = pieces
        .iter()
        .copied()
        .filter(|piece| !piece.starts_with("/*") && !piece.trim().is_empty())
        .collect();
    let mut owned = BTreeSet::new();
    // For each block that is open, whether it is the root's.
    let mut open: Vec<bool> = Vec::new();
    for (at, piece) in code.iter().enumerate() {
        match (*piece, code.get(at + 1)) {
            ("{", _) => open.push(code[..at].ends_with(&[":", "where", "(", ":", "root", ")"])),
            ("}", _) => {
                open.pop();
            }
            ("keyframes", Some(name)) => {
                owned.insert(*name);
            }
            ("container" | "container-name", Some(&":")) => owned.extend(code.get(at + 2)),
            (property, Some(&":")) if property.starts_with("--") && open.last() == Some(&false) => {
                owned.insert(property);
            }
            _ => {}
        }
    }
    owned
}

fn starts_a_word(piece: &str) -> bool {
    piece.starts_with(|c: char| c.is_ascii_alphabetic() || c == '-' || c == '_')
}

/// The sheet cut into comments, strings, words and single characters, which together are the sheet again.
fn pieces(css: &str) -> Vec<&str> {
    let mut pieces = Vec::new();
    let mut rest = css;
    while let Some(first) = rest.chars().next() {
        let length = match first {
            '/' if rest.starts_with("/*") => rest.find("*/").map_or(rest.len(), |end| end + 2),
            '"' | '\'' => string(rest, first),
            c if in_a_word(c) => rest.find(|c| !in_a_word(c)).unwrap_or(rest.len()),
            c => c.len_utf8(),
        };
        let (piece, after) = rest.split_at(length);
        pieces.push(piece);
        rest = after;
    }
    pieces
}

fn in_a_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '-' || c == '_'
}

/// The length of the string that `css` starts with, up to the `quote` that no backslash stands before.
fn string(css: &str, quote: char) -> usize {
    let mut escaped = false;
    for (at, c) in css.char_indices().skip(1) {
        if escaped {
            escaped = false;
        } else if c == '\\' {
            escaped = true;
        } else if c == quote {
            return at + quote.len_utf8();
        }
    }
    css.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(css: &str) -> String {
        let named = named(css);
        named
            .split_once('\n')
            .map(|(_, rest)| rest.to_owned())
            .unwrap_or_default()
    }

    #[test]
    fn the_sheet_cut_in_pieces_is_the_sheet() {
        let css = include_str!("components.css");
        assert_eq!(pieces(css).concat(), css);
    }

    #[test]
    fn each_word_that_a_page_could_use_becomes_the_librarys() {
        for (written, served) in [
            (
                ".item > .a-b:not(.c) {}",
                ".prosopon-item > .prosopon-a-b:not(.prosopon-c) {}",
            ),
            (".a{margin:1.5rem .5em}", ".prosopon-a{margin:1.5rem .5em}"),
            (
                "/* .a */ .b{content:\"\\\".c\"}",
                "/* .a */ .prosopon-b{content:\"\\\".c\"}",
            ),
            (
                "@keyframes dim {} .a{animation:dim 1s}",
                "@keyframes prosopon-dim {} .prosopon-a{animation:prosopon-dim 1s}",
            ),
            (
                ".a{container:box / inline-size} @container box (width > 1px) {}",
                ".prosopon-a{container:prosopon-box / inline-size} @container prosopon-box (width > 1px) {}",
            ),
            (
                ":where(:root){--paper:0} .a{--rim:var(--tap);top:calc(var(--rim) + var(--paper))}",
                ":where(:root){--paper:0} .prosopon-a{--prosopon-rim:var(--tap);top:calc(var(--prosopon-rim) + var(--paper))}",
            ),
        ] {
            assert_eq!(body(written), served);
        }
    }
}
