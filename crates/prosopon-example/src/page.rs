use components::lists::{Answered, list};
use prodrome_json::FromJson;
use prosopon::{Device, Never, Reply, ToastKind, answered};
use prosopon_store::proof::{Session, Writer};
use prosopon_store::run::Run;
use prosopon_store::server::{Server, Stored, genesis_named};
use prosopon_store::shelf::Shelf;
use viewtree::kit::button;
use viewtree::node::{block, slot};
use viewtree::optic::{All, Each, Then, Via};
use viewtree::page::{Expresses, HostedPage, Writing};
use viewtree::replica::Computes;
use viewtree::state::{Known, Set, Update};
use viewtree::{Answer, Handle, Node, Parts, Text, view};

use crate::added::{Added, words};
use crate::office::{ADDED, STORE};
use crate::row::{Row, RowId, Rows, Said};
use crate::tally::TASKS;
use crate::tasks::{Event, Tasks, vocabulary};
use crate::{Ask, Effect, Wire};

/// How long the clock waits between two lines of the feed (ms).
pub const TICK: u32 = 2000;

/// The lines the feed starts with: enough that a phone scrolls.
const FIRST_LINES: u32 = 12;

/// What the page is made of, and where each part lives: the tasks and the count of tasks added are shared through
/// the store, the rest is only what this page shows.
#[derive(Parts)]
#[store(Shelf<Tasks, Session, Server>)]
#[expect(
    dead_code,
    reason = "a struct of parts names them; it is never a value"
)]
pub struct State {
    #[place(shared = "tasks")]
    tasks: Tasks,
    #[place(shared = "tasks")]
    added: Added,
    #[place(view)]
    count: Set<i64>,
    #[place(view)]
    rows: Set<Rows>,
    /// The readings of the clock the page has heard.
    #[place(view)]
    ticks: Set<u32>,
}

/// What the person and the world do.
#[derive(Debug, Clone)]
pub enum Act {
    Increment,
    Decrement,
    AddRow,
    Row(RowId, Said),
    /// The person asks that a task be done.
    Take(String),
    /// The person asks that a done task be open again.
    Undo(String),
    /// The person adds a task.
    AddTask,
    /// The host's answer to an [`Ask`].
    Answered(Ask, Answer<Text>),
}

#[derive(Debug, FromJson)]
struct Seed {
    /// The name of this opening of the page.
    run: Run,
    /// Whose writes these are.
    actor: String,
    /// The wall clock, in ms since 1970, when the page's clock read zero.
    epoch: u64,
    /// What this device kept of the store.
    device: Device,
    holder: Beside,
}

/// Who stands between the page and its device.
#[derive(Debug, FromJson)]
enum Beside {
    /// The office, with what it holds as the page opens. The page alone has what the device kept, so it folds the tasks,
    /// also with no network.
    Office(Box<Stored>),
    /// A thread, which has what the device kept and answers with no network, so the page folds nothing.
    Thread,
}

/// How the host opens the page: the replica of the tasks, read from what the store held.
#[derive(FromJson)]
#[serde(try_from = "Seed")]
pub struct Flags {
    store: Shelf<Tasks, Session, Server>,
    tasks: Computes<Shelf<Tasks, Session, Server>, Tasks>,
}

impl TryFrom<Seed> for Flags {
    type Error = String;
    fn try_from(
        Seed {
            run,
            actor,
            epoch,
            device,
            holder,
        }: Seed,
    ) -> Result<Self, String> {
        let writer = Writer::session(run, &actor, epoch)?;
        let (store, tasks) = match holder {
            Beside::Office(frame) => (
                Shelf::open(&vocabulary()?, writer, &frame, &device)?,
                Computes::tab(),
            ),
            Beside::Thread => (
                Shelf::kept(&vocabulary()?, writer, &genesis_named(STORE)?, &device)?,
                Computes::server(TASKS),
            ),
        };
        Ok(Self { store, tasks })
    }
}

impl Flags {
    pub(crate) fn store(&self) -> Shelf<Tasks, Session, Server> {
        self.store.clone()
    }
}

impl From<Flags> for Shelf<Tasks, Session, Server> {
    fn from(flags: Flags) -> Self {
        flags.store
    }
}

/// What the host answers an [`Ask::Typeset`] with.
#[derive(Debug, FromJson)]
struct Typeset {
    html: String,
}

pub struct Example;

impl Expresses for Example {
    type State = State;
    type Act = Act;
    type Effect = Effect;
    type Flags = Flags;

    fn page() -> Writing<State, Act, Effect, Flags> {
        Writing {
            init,
            act,
            view,
            replica,
            now,
        }
    }
}

/// The count of the tasks added is read from the office, whatever stands beside the page.
fn replica(flags: &Flags) -> StateReplica {
    StateReplica {
        store: flags.store(),
        tasks: flags.tasks.clone(),
        added: Computes::server(ADDED),
    }
}

fn now(known: &Known<State>) -> u64 {
    u64::from(known.ticks.value) * u64::from(TICK)
}

fn init(_: Flags) -> (Vec<Act>, Vec<Effect>) {
    (Vec::new(), vec![typeset(0), tick()])
}

fn act(known: &Known<State>, act: Act) -> (Update<State>, Vec<Effect>) {
    match act {
        Act::Increment => counted(known.count.value.saturating_add(1)),
        Act::Decrement => counted(known.count.value.saturating_sub(1)),
        Act::AddRow => {
            let id = RowId::after(known.rows.value.0.len());
            let mut rows = known.rows.value.0.clone();
            rows.push(Row {
                id,
                words: String::new(),
            });
            (
                State::rows(Rows(rows)),
                vec![Effect::Focus { field: id.key() }],
            )
        }
        Act::Row(id, said) => (
            State::rows(Rows(said_by(known.rows.value.0.clone(), id, said))),
            vec![],
        ),
        Act::Take(id) => (State::tasks(Event::Take { id }), vec![]),
        Act::Undo(id) => (State::tasks(Event::Undo { id }), vec![]),
        Act::AddTask => {
            let n = known.tasks.value.len() + 1;
            let add = Event::Add {
                id: format!("added-{n}"),
                title: format!("Task {n}"),
            };
            (State::tasks(add), vec![])
        }
        Act::Answered(Ask::Typeset { count }, answer) => {
            (Update::none(), typeset_answered(count, answer))
        }
        Act::Answered(Ask::Tick, _) => (
            State::ticks(known.ticks.value.saturating_add(1)),
            vec![tick()],
        ),
    }
}

fn view(known: &Known<State>) -> Node<Act> {
    let now = now(known);
    let answered = Answered::of(&known.tasks);
    let tasks = list(
        &Then(Via::<State, StateTasks>::new(), Each::<Tasks>::new()),
        known,
        answered,
        now,
        "tasklist",
        "No tasks yet.",
        &(),
        |((), id), task, mark, ()| task.row(id).draw(mark),
        |((), id)| format!("task-{id}"),
        |_, act| act,
    );
    let ends = (
        known.rows.value.0.first().map(|r| r.id),
        known.rows.value.0.last().map(|r| r.id),
    );
    let rows = list(
        &All::<Rows>::new(),
        &known.rows.value,
        Answered::In,
        now,
        "rowlist",
        "No rows yet.",
        &ends,
        |id, row, _, (first, last)| row.view(Some(*id) == *first, Some(*id) == *last),
        |id| id.key(),
        |id, said| Act::Row(*id, said),
    );
    let feed = feed(known.ticks.value).into_iter().map(|n| {
        (
            format!("line-{n}"),
            view! { Li "line" [format!("Line {n}")] },
        )
    });
    view! { Div "example" [
        view! { Section "counter" [
            view! { P "count" [format!("Count: {}", known.count.value)] },
            button("decrement", "-", Act::Decrement),
            button("increment", "+", Act::Increment),
        ] },
        view! { Section "typeset" [block(Ask::key(known.count.value), known.count.value.to_string())] },
        view! { Section "tasks" [
            view! { P "added" [words(&known.added)] },
            // A new task is named by how many there are, so there is no button before the page knows it.
            slot((answered == Answered::In).then(|| button("addtask", "Add a task", Act::AddTask))),
            tasks,
        ] },
        view! { Section "feed" [view! { Ul "lines" => feed }] },
        view! { Section "rows" [
            button("add", "Add a row", Act::AddRow),
            rows,
        ] },
    ] }
}

/// The lines of the feed, newest first, after the clock has been heard `ticks` times: a new line comes inside the
/// first screen on every other reading and at the top of the feed on the rest.
fn feed(ticks: u32) -> Vec<u32> {
    let mut lines: Vec<u32> = (0..FIRST_LINES).rev().collect();
    for n in FIRST_LINES..FIRST_LINES + ticks {
        let at = if n.is_multiple_of(2) { 2 } else { 0 };
        lines.insert(at.min(lines.len()), n);
    }
    lines
}

fn counted(count: i64) -> (Update<State>, Vec<Effect>) {
    (State::count(count), vec![typeset(count)])
}

/// A row that is gone, or already at the end it is moved toward, changes nothing.
fn said_by(mut rows: Vec<Row>, id: RowId, said: Said) -> Vec<Row> {
    let Some(at) = rows.iter().position(|r| r.id == id) else {
        return rows;
    };
    match said {
        Said::Typed(words) => rows[at].words = words,
        Said::Up => {
            if let Some(above) = at.checked_sub(1) {
                rows.swap(above, at);
            }
        }
        Said::Down => {
            if at + 1 < rows.len() {
                rows.swap(at, at + 1);
            }
        }
    }
    rows
}

fn tick() -> Effect {
    Effect::Timer {
        ask: Ask::Tick,
        after: TICK,
    }
}

fn typeset(count: i64) -> Effect {
    Effect::Get {
        ask: Ask::Typeset { count },
        path: format!("/typeset/{count}"),
    }
}

fn typeset_answered(count: i64, answer: Answer<Text>) -> Vec<Effect> {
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

/// An input says nothing to this page but an answer: it keeps nothing, has no other ask and no
/// surroundings, and does not keep its place in the address.
fn heard(input: prosopon::Input<Never, Never, Ask, Never>) -> Option<Act> {
    match input {
        prosopon::Input::Answered { ask, answer } => Some(Act::Answered(ask, answer)),
        prosopon::Input::Kept { .. } | prosopon::Input::Moved { .. } => None,
        prosopon::Input::Context(never)
        | prosopon::Input::Held { ask: never, .. }
        | prosopon::Input::Changed { ask: never, .. }
        | prosopon::Input::Heard { ask: never, .. }
        | prosopon::Input::Opened { ask: never }
        | prosopon::Input::Lost { ask: never } => match never {},
    }
}

impl HostedPage for Example {
    type Told = prosopon::Effect<Handle, Never, Never>;
    fn told(effect: Effect, ask: impl FnMut(Ask) -> Handle) -> Self::Told {
        effect.map(ask)
    }

    type Input = Wire;
    fn input(input: Wire, ask: impl FnOnce(Handle) -> Option<Ask>) -> Option<Act> {
        input
            .resolve(|h| ask(h).map(prosopon::Slot::<Never, Ask, Never>::Asked))
            .and_then(|i| heard(i.bare()))
    }

    type Reply = Reply<Handle, Handle>;
    fn reply(
        reply: Self::Reply,
        text: Vec<u8>,
        ask: impl FnOnce(Handle) -> Option<Ask>,
    ) -> Option<Act> {
        reply
            .resolve(|h| ask(h).map(prosopon::Slot::<Never, Ask, Never>::Asked))
            .and_then(|r| heard(r.with(text)))
    }
}
