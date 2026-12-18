use prodrome_json::FromJson;
use serde::Serialize;
use viewtree::kit::{button, para};
use viewtree::{Node, view};

use crate::msg::Msg;

/// A task's name, given by the box and never reused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, FromJson, Serialize)]
pub struct TaskId(pub u32);

/// One of the person's acts on a task, numbered once when the person makes it. The number goes to the box in the
/// request and comes back in the frame that says how the act ended, which is how the runtime knows that frame is
/// the person's own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, FromJson, Serialize)]
pub struct ActId(pub u32);

/// What the person asks of a task.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Take,
    Undo,
}

impl Step {
    #[must_use]
    pub const fn path(self) -> &'static str {
        match self {
            Step::Take => "take",
            Step::Undo => "undo",
        }
    }
}

/// Where the box keeps a task, as it says so.
#[derive(Debug, Clone, PartialEq, Eq, FromJson)]
#[serde(tag = "state", rename_all = "lowercase")]
pub enum Standing {
    Open,
    Done,
    /// The box would not do it, in its words.
    Refused {
        words: String,
    },
}

/// What this page shows of a task.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    /// The person asked and the box has not said.
    Sending(Step),
    Settled(Standing),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Task {
    pub id: TaskId,
    pub title: String,
    pub state: State,
}

/// A task as the box sends it.
#[derive(Debug, Clone, FromJson)]
pub struct Told {
    pub id: TaskId,
    pub title: String,
    #[serde(flatten)]
    pub standing: Standing,
}

impl From<Told> for Task {
    fn from(
        Told {
            id,
            title,
            standing,
        }: Told,
    ) -> Self {
        Task {
            id,
            title,
            state: State::Settled(standing),
        }
    }
}

/// What the box sends down the tasks stream: every task as it now stands, and the acts of the person's it ends
/// (none for the list the stream opens with).
#[derive(Debug, Clone, FromJson)]
pub struct Frame {
    pub settles: Vec<ActId>,
    pub tasks: Vec<Told>,
}

impl Task {
    #[must_use]
    pub fn view(&self) -> Node<Msg> {
        let id = self.id;
        let (state, press) = match &self.state {
            State::Sending(_) => ("Sending…".to_owned(), None),
            State::Settled(Standing::Open) => ("Open".to_owned(), Some(("Done", Msg::Take(id)))),
            State::Settled(Standing::Done) => ("Done".to_owned(), Some(("Undo", Msg::Undo(id)))),
            State::Settled(Standing::Refused { words }) => (
                format!("Refused: {words}"),
                Some(("Try again", Msg::Take(id))),
            ),
        };
        let press = press.map(|(label, msg)| ("press".to_owned(), button("press", label, msg)));
        let parts = [
            ("title".to_owned(), para("title", self.title.as_str())),
            ("state".to_owned(), para("state", state)),
        ]
        .into_iter()
        .chain(press);
        view! { Li "task" => parts }
    }
}
