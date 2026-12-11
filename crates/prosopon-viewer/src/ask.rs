use prodrome::event::Hash;

/// A question this program asks the host and takes the answer of later.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Ask {
    /// The names of the store's objects, its `index.json`.
    Names,
    /// One object's print.
    Object(Hash),
    /// The list laid out as a Typst document.
    Typeset,
}

viewtree::kinded!(Ask: Names, Object, Typeset);

impl Ask {
    /// Where the host typesets the list, which it answers with the page count of the document.
    pub const LIST: &str = "/typeset/list";
}
