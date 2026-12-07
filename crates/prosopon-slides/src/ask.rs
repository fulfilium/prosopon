use std::num::NonZeroUsize;

use prodrome_json::FromJson;

use crate::deck::{Deck, Note};

/// A question this program asks the host and takes the answer of later.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Ask {
    /// The deck's pages, once they are typeset.
    Pages,
    /// The store's answer to a write of the place.
    Said,
}

viewtree::kinded!(Ask: Pages, Said);

impl Ask {
    /// The host reads the label in the path and answers with each `metadata` the source labels
    /// `<notes>`.
    pub const PATH: &str = "/pages/notes";
}

/// What the host answers [`Ask::Pages`] with: the count of the pages, and the notes on them.
#[derive(Debug, FromJson)]
pub struct Pages {
    pub pages: usize,
    pub metadata: Vec<Note>,
}

impl Pages {
    /// # Errors
    /// A document has a page; an answer of none is not one.
    pub fn deck(self) -> Result<Deck, String> {
        NonZeroUsize::new(self.pages)
            .map(|count| Deck::new(count, self.metadata))
            .ok_or_else(|| "the typesetter answered with no page".to_owned())
    }
}
