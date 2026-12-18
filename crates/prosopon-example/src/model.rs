use prodrome_json::FromJson;
use prosopon::{ToastKind, answered};
use viewtree::kit::{button, para};
use viewtree::node::block;
use viewtree::{Answer, Node, Text, view};

use crate::Act;
use crate::Effect;
use crate::ask::Ask;
use crate::msg::Msg;
use crate::row::{Row, RowId, Said};
use crate::task::{ActId, Standing, State, Step, Task, TaskId};

#[derive(Debug, Clone, Default)]
pub struct Model {
    count: i64,
    rows: Vec<Row>,
    next: u32,
    /// The lines of the feed, newest first as the clock brings them.
    feed: Vec<u32>,
    ticks: u32,
    /// The person's tasks as the box last said, with the acts the person has asked since.
    tasks: Vec<Task>,
    /// The number the next act of the person's gets.
    acts: u32,
}

/// How long the clock waits between two lines of the feed (ms).
const TICK: u32 = 2000;

/// The lines the feed starts with: enough that a phone scrolls.
const FIRST_LINES: u32 = 12;

/// What the host answers an [`Ask::Typeset`] with.
#[derive(Debug, FromJson)]
struct Typeset {
    html: String,
}

impl Model {
    /// The first count is typeset too.
    #[must_use]
    pub fn start() -> (Self, Vec<Effect>) {
        let model = Self {
            feed: (0..FIRST_LINES).rev().collect(),
            ticks: FIRST_LINES,
            ..Self::default()
        };
        let asked = model.typeset();
        (model, vec![asked, tick()])
    }

    #[must_use]
    pub fn count(&self) -> i64 {
        self.count
    }

    #[must_use]
    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    #[must_use]
    pub fn tasks(&self) -> &[Task] {
        &self.tasks
    }

    pub fn update(&mut self, msg: Msg) -> Vec<Effect> {
        match msg {
            Msg::Increment => self.count_to(self.count.saturating_add(1)),
            Msg::Decrement => self.count_to(self.count.saturating_sub(1)),
            Msg::AddRow => {
                let id = RowId(self.next);
                self.next += 1;
                self.rows.push(Row {
                    id,
                    words: String::new(),
                });
                vec![Effect::Focus { field: id.key() }]
            }
            Msg::Row(id, said) => {
                self.said(id, said);
                Vec::new()
            }
            Msg::Take(id) => self.act(id, Step::Take),
            Msg::Undo(id) => self.act(id, Step::Undo),
            Msg::Tasks(Ok(frame)) => {
                self.tasks = frame.tasks.into_iter().map(Task::from).collect();
                Vec::new()
            }
            Msg::Tasks(Err(words)) => vec![Effect::Toast {
                words,
                kind: ToastKind::Error,
            }],
            Msg::Answered(Ask::Act { task, .. }, answer) => self.acted(task, answer),
            Msg::Answered(Ask::Typeset { count }, answer) => typeset(count, answer),
            Msg::Answered(Ask::Tick, _) => self.ticked(),
        }
    }

    /// The person asks of a task what `step` says: it shows as sent at once, and the request goes to the box with
    /// the act's number. A task that is gone, or that `step` would not move, is left as it is.
    fn act(&mut self, id: TaskId, step: Step) -> Vec<Effect> {
        let Some(task) = self.tasks.iter_mut().find(|t| t.id == id) else {
            return Vec::new();
        };
        match (&task.state, step) {
            (State::Settled(Standing::Open | Standing::Refused { .. }), Step::Take)
            | (State::Settled(Standing::Done), Step::Undo) => {}
            (State::Sending(_), Step::Take | Step::Undo)
            | (State::Settled(Standing::Done), Step::Take)
            | (State::Settled(Standing::Open | Standing::Refused { .. }), Step::Undo) => {
                return Vec::new();
            }
        }
        let act = ActId(self.acts);
        self.acts += 1;
        task.state = State::Sending(step);
        vec![Effect::Post {
            ask: Ask::Act { act, task: id },
            path: format!("/tasks/{}/{}", id.0, step.path()),
            body: Act { act },
        }]
    }

    /// The box's word on a request. Taken in, it says nothing more: how the act ends comes on the stream. Refused
    /// outright, the task shows the words.
    fn acted(&mut self, id: TaskId, answer: Answer<Text>) -> Vec<Effect> {
        if let Answer::Refused { words, .. } = answer
            && let Some(task) = self.tasks.iter_mut().find(|t| t.id == id)
        {
            task.state = State::Settled(Standing::Refused { words });
        }
        Vec::new()
    }

    /// A reading of the clock: a new line, inside the first screen on every other tick and at the top of
    /// the feed on the rest, and the clock asked again.
    fn ticked(&mut self) -> Vec<Effect> {
        let at = if self.ticks.is_multiple_of(2) { 2 } else { 0 };
        self.feed.insert(at.min(self.feed.len()), self.ticks);
        self.ticks += 1;
        vec![tick()]
    }

    fn count_to(&mut self, count: i64) -> Vec<Effect> {
        self.count = count;
        vec![self.typeset()]
    }

    fn typeset(&self) -> Effect {
        Effect::Get {
            ask: Ask::Typeset { count: self.count },
            path: format!("/typeset/{}", self.count),
        }
    }

    /// A row that is gone, or already at the end it is moved toward, changes nothing.
    fn said(&mut self, id: RowId, said: Said) {
        let Some(at) = self.rows.iter().position(|r| r.id == id) else {
            return;
        };
        match said {
            Said::Typed(words) => self.rows[at].words = words,
            Said::Up => {
                if let Some(above) = at.checked_sub(1) {
                    self.rows.swap(above, at);
                }
            }
            Said::Down => {
                if at + 1 < self.rows.len() {
                    self.rows.swap(at, at + 1);
                }
            }
        }
    }

    #[must_use]
    pub fn view(&self) -> Node<Msg> {
        let last = self.rows.len().saturating_sub(1);
        let rows = self.rows.iter().enumerate().map(|(i, row)| {
            let id = row.id;
            (
                id.key(),
                row.view(i == 0, i == last)
                    .map(move |said| Msg::Row(id, said)),
            )
        });
        let tasks = self
            .tasks
            .iter()
            .map(|task| (format!("task-{}", task.id.0), task.view()));
        let feed = self.feed.iter().map(|n| {
            (
                format!("line-{n}"),
                view! { Li "line" [format!("Line {n}")] },
            )
        });
        view! { Div "example" [
            view! { Section "counter" [
                para("count", format!("Count: {}", self.count)),
                button("decrement", "-", Msg::Decrement),
                button("increment", "+", Msg::Increment),
            ] },
            view! { Section "typeset" [block(Ask::key(self.count), self.count.to_string())] },
            view! { Section "tasks" [view! { Ul "tasklist" => tasks }] },
            view! { Section "feed" [view! { Ul "lines" => feed }] },
            view! { Section "rows" [
                button("add", "Add a row", Msg::AddRow),
                view! { Ul "rowlist" => rows },
            ] },
        ] }
    }
}

fn tick() -> Effect {
    Effect::Timer {
        ask: Ask::Tick,
        after: TICK,
    }
}

fn typeset(count: i64, answer: Answer<Text>) -> Vec<Effect> {
    match answered::<Typeset>(answer) {
        Ok(Typeset { html }) => vec![Effect::Rendered {
            pairs: vec![(Ask::key(count), html)],
        }],
        Err(words) => vec![Effect::Toast {
            words,
            kind: ToastKind::Error,
        }],
    }
}
