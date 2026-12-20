use prodrome_json::FromJson;
use prosopon::{ToastKind, answered};
use prosopon_store::shelf::Reach;
use prosopon_store::stored::Stored;
use prosopon_store::tasks::{Event, Standing, Tasks};
use viewtree::gap::{Mark, offline_line};
use viewtree::kit::{button, para};
use viewtree::node::block;
use viewtree::state::{Known, Set, Update};
use viewtree::{Answer, Node, Parts, Text, view};

use crate::Effect;
use crate::ask::Ask;
use crate::msg::Msg;
use crate::row::{Row, RowId, Said};
use crate::task::{self, Frame, Sent};

/// What the page keeps, a part to a field. The tasks are the store's, and the rest is the view's.
#[derive(Parts)]
#[expect(
    dead_code,
    reason = "the fields only name parts: no value of Page is ever made"
)]
pub struct Page {
    #[place(view)]
    count: Set<i64>,
    #[place(view)]
    rows: Set<Vec<Row>>,
    #[place(view)]
    next: Set<u32>,
    /// The lines of the feed, newest first as the clock brings them.
    #[place(view)]
    feed: Set<Vec<u32>>,
    #[place(view)]
    ticks: Set<u32>,
    #[place(shared = "tasks")]
    tasks: Tasks,
}

#[derive(Clone)]
pub struct Model(Stored<Page>);

/// How long the clock waits between two ticks (ms): a line of the feed, and the page's own time.
pub const TICK: u32 = 1000;

/// The lines the feed starts with: enough that a phone scrolls.
const FIRST_LINES: u32 = 12;

/// Where the box takes the objects it has not yet.
const SEND: &str = "/store/send";

/// What the host answers an [`Ask::Typeset`] with.
#[derive(Debug, FromJson)]
struct Typeset {
    html: String,
}

fn toast(words: String) -> Effect {
    Effect::Toast {
        words,
        kind: ToastKind::Error,
    }
}

impl Model {
    /// The first count is typeset too. The person's writes are `actor`'s, and the page's clock reads zero at `epoch`
    /// ms since 1970.
    #[must_use]
    pub fn start(actor: &str, epoch: u64) -> (Self, Vec<Effect>) {
        let mut model = Self(Stored::on(actor, epoch));
        model.run(
            &Page::feed((0..FIRST_LINES).rev().collect()).then(Page::ticks(FIRST_LINES)),
            &mut Vec::new(),
        );
        let effects = vec![model.typeset(), tick()];
        (model, effects)
    }

    #[must_use]
    pub fn known(&self) -> &Known<Page> {
        &self.0.known
    }

    #[must_use]
    pub fn count(&self) -> i64 {
        self.0.known.count.value
    }

    #[must_use]
    pub fn rows(&self) -> &[Row] {
        &self.0.known.rows.value
    }

    /// The page's own time (ms): what a write's age is read against.
    #[must_use]
    pub fn now(&self) -> u64 {
        u64::from(self.0.known.ticks.value) * u64::from(TICK)
    }

    /// Runs an update at the page's time. A write the store cannot be given in words is the person's to hear.
    fn run(&mut self, update: &Update<Page>, effects: &mut Vec<Effect>) {
        if let Err(words) = self.0.run(update, self.now()) {
            effects.push(toast(words));
        }
    }

    /// The objects the store has not taken, sent, on each tick until the store has them.
    fn sends(&self, effects: &mut Vec<Effect>) {
        match self.0.outbox() {
            Ok(objects) if objects.is_empty() => {}
            Ok(objects) => effects.push(Effect::Post {
                ask: Ask::Send,
                path: SEND.to_owned(),
                body: Sent { objects },
            }),
            Err(words) => effects.push(toast(words)),
        }
    }

    pub fn update(&mut self, msg: Msg) -> Vec<Effect> {
        let mut effects = Vec::new();
        match msg {
            Msg::Increment => self.count_to(self.count().saturating_add(1), &mut effects),
            Msg::Decrement => self.count_to(self.count().saturating_sub(1), &mut effects),
            Msg::AddRow => {
                let id = RowId(self.0.known.next.value);
                let mut rows = self.rows().to_vec();
                rows.push(Row {
                    id,
                    words: String::new(),
                });
                self.run(&Page::rows(rows).then(Page::next(id.0 + 1)), &mut effects);
                effects.push(Effect::Focus { field: id.key() });
            }
            Msg::Row(id, said) => {
                let rows = said_to(self.rows().to_vec(), id, said);
                self.run(&Page::rows(rows), &mut effects);
            }
            Msg::Press(id) => {
                let event = match self.0.known.tasks.value.get(&id).map(|t| &t.standing) {
                    Some(Standing::Done) => Event::Undo { id },
                    Some(Standing::Open | Standing::Disputed) => Event::Take { id },
                    None => return effects,
                };
                self.run(&Page::tasks(event), &mut effects);
                // The write goes when this timer is answered, not with the press: a post made in answer to a press
                // makes the host draw the pressed control busy, and a write has no mark but its gap. A timer's answer
                // is the person's own and is heard at once, so the write waits on nothing, not even the clock.
                effects.push(Effect::Timer {
                    ask: Ask::Flush,
                    after: 0,
                });
            }
            Msg::Store(Ok(frame)) => self.heard(frame, &mut effects),
            Msg::Store(Err(words)) => effects.push(toast(words)),
            Msg::Reach(reach) => {
                self.reach(reach, &mut effects);
                if reach == Reach::Online {
                    self.sends(&mut effects);
                }
            }
            Msg::Answered(Ask::Send, Answer::Done { body }) => {
                match answered::<Frame>(Answer::Done { body }) {
                    Ok(frame) => self.heard(frame, &mut effects),
                    Err(words) => effects.push(toast(words)),
                }
            }
            // No answer came: the store is out of reach. An answer that refuses is the store's own word and it is
            // reached.
            Msg::Answered(Ask::Send, Answer::Refused { status: 0, .. }) => {
                self.reach(Reach::Offline, &mut effects);
            }
            Msg::Answered(Ask::Send, Answer::Refused { words, .. }) => {
                self.reach(Reach::Online, &mut effects);
                effects.push(toast(words));
            }
            Msg::Answered(Ask::Typeset { count }, answer) => effects.extend(typeset(count, answer)),
            Msg::Answered(Ask::Tick, _) => self.ticked(&mut effects),
            Msg::Answered(Ask::Flush, _) => self.sends(&mut effects),
        }
        effects
    }

    /// What the store said is what the page holds of it, and the store is reached.
    fn heard(&mut self, Frame { objects, heads }: Frame, effects: &mut Vec<Effect>) {
        if let Err(words) = self.0.join(objects, heads) {
            effects.push(toast(words));
        }
        self.reach(Reach::Online, effects);
    }

    fn reach(&mut self, reach: Reach, effects: &mut Vec<Effect>) {
        if let Err(words) = self.0.reach(reach) {
            effects.push(toast(words));
        }
    }

    /// A reading of the clock: a new line, inside the first screen on every other tick and at the top of
    /// the feed on the rest, the page's time a second on, the clock asked again.
    fn ticked(&mut self, effects: &mut Vec<Effect>) {
        let ticks = self.0.known.ticks.value;
        let mut feed = self.0.known.feed.value.clone();
        let at = if ticks.is_multiple_of(2) { 2 } else { 0 };
        feed.insert(at.min(feed.len()), ticks);
        self.run(&Page::feed(feed).then(Page::ticks(ticks + 1)), effects);
        effects.push(tick());
    }

    fn count_to(&mut self, count: i64, effects: &mut Vec<Effect>) {
        self.run(&Page::count(count), effects);
        effects.push(self.typeset());
    }

    fn typeset(&self) -> Effect {
        Effect::Get {
            ask: Ask::Typeset {
                count: self.count(),
            },
            path: format!("/typeset/{}", self.count()),
        }
    }

    #[must_use]
    pub fn view(&self) -> Node<Msg> {
        let known = &self.0.known;
        let rows = known.rows.value.as_slice();
        let last = rows.len().saturating_sub(1);
        let rows = rows.iter().enumerate().map(|(i, row)| {
            let id = row.id;
            (
                id.key(),
                row.view(i == 0, i == last)
                    .map(move |said| Msg::Row(id, said)),
            )
        });
        let now = self.now();
        let tasks = known.tasks.value.iter().map(|(id, task)| {
            let mark = Mark::of(known.tasks.gap_of(id), now);
            (format!("task-{id}"), task::view(id, task, mark))
        });
        let feed = known.feed.value.iter().map(|n| {
            (
                format!("line-{n}"),
                view! { Li "line" [format!("Line {n}")] },
            )
        });
        view! { Div "example" [
            view! { Section "counter" [
                para("count", format!("Count: {}", known.count.value)),
                button("decrement", "-", Msg::Decrement),
                button("increment", "+", Msg::Increment),
            ] },
            view! { Section "typeset" [block(Ask::key(known.count.value), known.count.value.to_string())] },
            view! { Section "tasks" [view! { Ul "tasklist" => tasks }] },
            view! { Section "feed" [view! { Ul "lines" => feed }] },
            view! { Section "rows" [
                button("add", "Add a row", Msg::AddRow),
                view! { Ul "rowlist" => rows },
            ] },
            offline_line(&known.tasks),
        ] }
    }
}

/// A row that is gone, or already at the end it is moved toward, changes nothing.
fn said_to(mut rows: Vec<Row>, id: RowId, said: Said) -> Vec<Row> {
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

fn typeset(count: i64, answer: Answer<Text>) -> Vec<Effect> {
    match answered::<Typeset>(answer) {
        Ok(Typeset { html }) => vec![Effect::Rendered {
            pairs: vec![(Ask::key(count), html)],
        }],
        Err(words) => vec![toast(words)],
    }
}
