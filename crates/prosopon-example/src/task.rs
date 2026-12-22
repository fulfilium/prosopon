use components::{Item, item};

use crate::page::Act;
use crate::tasks::{Standing, Task};

impl Task {
    /// The row of the task `id`: its standing, and the press that changes it. Nothing here knows of a gap.
    #[must_use]
    pub fn row(&self, id: &str) -> Item<Act> {
        let (state, label, act) = match self.standing {
            Standing::Open => ("Open", "Done", Act::Take(id.to_owned())),
            Standing::Done => ("Done", "Undo", Act::Undo(id.to_owned())),
            Standing::Disputed => (
                "Done on one device, open on another",
                "Done",
                Act::Take(id.to_owned()),
            ),
        };
        item(&*self.title, state).press(label, act)
    }
}
