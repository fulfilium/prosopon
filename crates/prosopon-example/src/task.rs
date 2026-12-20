use viewtree::gap::Mark;
use viewtree::{Attr, Node, view};

use crate::page::Act;
use crate::tasks::{Standing, Task};

impl Task {
    /// The row of the task `id`, as its latest unsettled write `mark`s it: its standing, and the press that changes it.
    #[must_use]
    pub fn view(&self, id: &str, mark: Mark<'_>) -> Node<Act> {
        let (plain, label, act) = match self.standing {
            Standing::Open => ("Open", "Done", Act::Take(id.to_owned())),
            Standing::Done => ("Done", "Undo", Act::Undo(id.to_owned())),
            Standing::Disputed => (
                "Done on one device, open on another",
                "Done",
                Act::Take(id.to_owned()),
            ),
        };
        let parts = [
            (
                "title".to_owned(),
                viewtree::kit::para("title", self.title.as_str()),
            ),
            ("state".to_owned(), mark.secondary("state", plain)),
            ("press".to_owned(), mark.press("press", label, act)),
        ];
        view! { Li {Attr::Class => mark.row_class("task")} => parts }
    }
}
