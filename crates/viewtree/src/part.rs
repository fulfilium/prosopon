//! Whose names an element's classes are. A page writes plain words with [`view!`](crate::view) and [`node::el`](crate::node::el);
//! the library writes plain words too, with the crate `partnames` or here with [`el`], and each is kept under the
//! library's prefix, so no rule of a page meets a part by a word they share.

use crate::node::El;
use crate::{Attr, Tag};

/// Makes a name of a word.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Names(pub(crate) &'static str);

pub const PAGE: Names = Names("");
pub const LIBRARY: Names = Names("prosopon-");

impl Names {
    /// The name of each of `words`, which spaces part.
    #[must_use]
    pub fn of(self, words: &str) -> String {
        let names: Vec<String> = words
            .split_whitespace()
            .map(|word| format!("{}{word}", self.0))
            .collect();
        names.join(" ")
    }
}

/// An element of the library's, whose classes are the library's names.
#[must_use]
pub fn el<M>(tag: Tag) -> El<M> {
    El::new(LIBRARY, tag)
}

/// The library's `class` with `own` beside it, the words that a page gives a part for its own rules.
#[must_use]
pub fn el_for<M>(tag: Tag, class: &str, own: &str) -> El<M> {
    El::new(PAGE, tag).set(Attr::Class, format!("{} {own}", LIBRARY.of(class)))
}
