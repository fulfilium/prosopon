use prodrome_json::FromJson;
use viewtree::{Answer, Text};

use crate::address::{Fragment, Refused};
use crate::ask::Ask;

#[derive(Debug, Clone)]
pub enum Msg {
    /// The host's answer to an [`Ask`].
    Answered(Ask, Answer<Text>),
    /// The page's address moved: the fragment it holds now, read.
    Moved(Result<Fragment, Refused>),
}

/// What the host tells the page of its address when the address moves: the fragment, as `location.hash` holds it,
/// and the directory the page is served from, as [`Opening`](crate::Opening) holds it.
#[derive(Debug, Clone, FromJson)]
pub struct Location {
    pub base: String,
    pub hash: String,
}
