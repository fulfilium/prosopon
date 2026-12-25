use std::num::NonZeroUsize;

use prodrome_json::FromJson;
use prosopon::{Asks, Waits};
use serde::Serialize;
use ts_rs::TS;

use crate::deck::{Deck, Note};

/// A question this program asks the host and takes the answer of later.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Ask {
    /// The deck's pages, once they are typeset.
    Pages(Waits<(), Pages>),
    /// The store's answer to a write of the place.
    Said,
}

viewtree::kinded!(Ask: Pages, Said);

/// What this program asks of its own page's script, with an ask an `A`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "type")]
pub enum Own<A> {
    /// Typeset the deck.
    Pages { ask: Waits<A, Pages> },
}

impl<A, B> Asks<A, B> for Own<A> {
    type Mapped = Own<B>;

    fn map(self, f: &mut impl FnMut(A) -> B) -> Own<B> {
        match self {
            Own::Pages { ask } => Own::Pages { ask: ask.map(f) },
        }
    }
}

/// The typeset deck: the count of its pages, and each `metadata` the source labels `<notes>`.
#[derive(Debug, FromJson, TS)]
pub struct Pages {
    #[ts(type = "number")]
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
