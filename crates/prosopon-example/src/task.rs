use prodrome_json::FromJson;
use prosopon_store::shelf::Object;
use prosopon_store::tasks::{Standing, Task};
use serde::{Deserialize, Serialize};
use viewtree::gap::Mark;
use viewtree::{Node, view};

use crate::msg::Msg;

/// What the store sends down its stream, and answers a send with: the objects it holds and the heads its history
/// reaches.
#[derive(Debug, Clone, FromJson, Serialize)]
pub struct Frame {
    pub objects: Vec<Object>,
    pub heads: Vec<String>,
}

/// The body of a send: the objects the store has not taken.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sent {
    pub objects: Vec<Object>,
}

/// A task row: its title, its standing (or the mark's words in its place), and its press.
#[must_use]
pub fn view(id: &str, task: &Task, mark: Mark<'_>) -> Node<Msg> {
    let (plain, press) = match task.standing {
        Standing::Open => ("Open", "Done"),
        Standing::Done => ("Done", "Undo"),
        Standing::Disputed => ("Done on one device, open on another", "Done"),
    };
    let parts = [
        (
            "title".to_owned(),
            viewtree::kit::para("title", task.title.as_str()),
        ),
        ("state".to_owned(), mark.secondary("state", plain)),
        (
            "press".to_owned(),
            mark.press("press", press, Msg::Press(id.to_owned())),
        ),
    ];
    let class = mark.row_class("task");
    view! { Li {viewtree::Attr::Class => class} => parts }
}
