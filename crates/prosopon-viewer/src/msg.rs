use viewtree::{Answer, Text};

use prosopon_store::Ask;

#[derive(Debug, Clone)]
pub enum Msg {
    /// The host's answer to an [`Ask`].
    Answered(Ask, Answer<Text>),
    /// The page's address moved to this fragment, as `location.hash` holds it.
    Moved(String),
}
