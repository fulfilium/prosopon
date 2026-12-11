use viewtree::{Answer, Text};

use crate::ask::Ask;

#[derive(Debug, Clone)]
pub enum Msg {
    /// The host's answer to an [`Ask`].
    Answered(Ask, Answer<Text>),
}
