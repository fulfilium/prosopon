use prodrome::event::Hash;

/// A question this program asks the host and takes the answer of later.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Ask {
    /// The names of the objects of the link's store of this place, its `index.json`.
    Index(usize),
    /// GitHub's listing of the repository's files, which names them when the store has no `index.json`.
    Tree(usize),
    /// One object's print, of the link's store of this place.
    Object(usize, Hash),
    /// The instant the page stops waiting for the stores.
    Deadline,
    /// The list laid out as a Typst document.
    Typeset,
}

viewtree::kinded!(Ask: Index, Tree, Object, Deadline, Typeset);

impl Ask {
    /// Where the host typesets the list, which it answers with the page count of the document.
    pub const LIST: &str = "/typeset/list";
}
