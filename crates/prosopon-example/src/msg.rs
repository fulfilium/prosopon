use viewtree::{Answer, Text};

use crate::ask::Ask;
use crate::row::{RowId, Said};
use crate::task::{Frame, TaskId};

#[derive(Debug, Clone)]
pub enum Msg {
    Increment,
    Decrement,
    AddRow,
    Row(RowId, Said),
    /// The person asks that a task be done.
    Take(TaskId),
    /// The person asks that a done task be open again.
    Undo(TaskId),
    /// A frame of the tasks stream, or the words for why it could not be read.
    Tasks(Result<Frame, String>),
    /// The host's answer to an [`Ask`].
    Answered(Ask, Answer<Text>),
}
