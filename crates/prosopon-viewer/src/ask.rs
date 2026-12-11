use prodrome::event::Hash;

/// A question this program asks the host and takes the answer of later.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Ask {
    /// The names of the store's objects, its `index.json`.
    Index,
    /// GitHub's listing of the repository's files, which names them when the store has no `index.json`.
    Tree,
    /// One object's print.
    Object(Hash),
    /// The instant the page stops waiting for the store.
    Deadline,
    /// The list laid out as a Typst document.
    Typeset,
}

viewtree::kinded!(Ask: Index, Tree, Object, Deadline, Typeset);

impl Ask {
    /// Where the host typesets the list, which it answers with the page count of the document.
    pub const LIST: &str = "/typeset/list";
}
