use viewtree::{Answer, Text};

use crate::ask::Ask;
use crate::row::{RowId, Said};
use crate::task::Frame;

#[derive(Debug, Clone)]
pub enum Msg {
    Increment,
    Decrement,
    AddRow,
    Row(RowId, Said),
    /// The person presses a task's own button: done if it is open, open again if it is done. On a refused row the
    /// same press is the one that says "Try again".
    Press(String),
    /// What the store sent, or the words for why it could not be read.
    Store(Result<Frame, String>),
    /// The store can be reached again, or can not.
    Reach(crate::Reach),
    /// The host's answer to an [`Ask`].
    Answered(Ask, Answer<Text>),
}
