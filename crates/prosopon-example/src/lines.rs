//! The Lines page: a list of lines taller than a phone, whose last line the clock sends to the front, and a page for
//! each line.
//! The address holds which of them is shown (`#line-3`), and each row is a plain link to its line.

use std::collections::BTreeMap;

use components::{Answered, Back, Go, Title, item, label, list, page as shell};
use prodrome_json::FromJson;
use prosopon::{Never, Reply};
use viewtree::host::Hosted;
use viewtree::optic::All;
use viewtree::{Beside, Handle, Node, Program};

use crate::page::TICK;

/// Enough lines that a phone scrolls.
const LINES: u32 = 16;

/// Which page of the program the address names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    List,
    Line(u32),
}

impl Place {
    /// `#line-3` names a line the list holds; any other fragment names the list.
    fn read(hash: &str) -> Self {
        hash.strip_prefix("#line-")
            .and_then(|digits| digits.parse().ok())
            .filter(|n| (1..=LINES).contains(n))
            .map_or(Place::List, Place::Line)
    }

    fn href(self) -> String {
        match self {
            Place::List => "#".to_owned(),
            Place::Line(n) => format!("#line-{n}"),
        }
    }
}

/// The clock's next reading, the one thing the page asks for.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Ask {
    Tick,
}

viewtree::kinded!(Ask: Tick);

/// Where the page opens.
#[derive(Debug, Clone, FromJson)]
pub struct Opening {
    hash: String,
}

#[derive(Debug, Clone)]
pub enum Msg {
    To(Place),
    Ticked,
}

#[derive(Debug, Clone)]
pub struct Model {
    place: Place,
    /// How many times the clock has sent the last line to the front, counted round the list.
    turns: u32,
}

type Effect = prosopon::Effect<Ask, Never, Never>;
type Slot = prosopon::Slot<Never, Ask, Never>;

pub struct Lines;

impl Program for Lines {
    type Model = Model;
    type Msg = Msg;
    type Effect = Effect;
    type Flags = Opening;
    type Slot = Slot;
    type Sub = Never;

    fn init(Opening { hash }: Opening) -> (Model, Vec<Effect>) {
        let model = Model {
            place: Place::read(&hash),
            turns: 0,
        };
        (model, vec![tick()])
    }

    fn update(model: &mut Model, msg: Msg) -> Vec<Effect> {
        match msg {
            Msg::To(place) => {
                model.place = place;
                Vec::new()
            }
            Msg::Ticked => {
                model.turns = (model.turns + 1) % LINES;
                vec![tick()]
            }
        }
    }

    fn view(model: &Model) -> Node<Msg> {
        match model.place {
            Place::List => shell("Lines", Back::Nowhere, rows(model.turns)),
            Place::Line(n) => shell(
                title(n),
                Back::To("Lines".into(), Go::Link(Place::List.href())),
                label("Every two seconds the clock sends the last line of the list to the front."),
            ),
        }
    }
}

/// The lines, after the clock has sent the last one to the front `turns` times.
fn rows(turns: u32) -> Node<Msg> {
    let lines: BTreeMap<(u32, u32), String> = (0..LINES)
        .map(|at| (at, (at + LINES - turns) % LINES + 1))
        .map(|(at, n)| ((at, n), title(n)))
        .collect();
    list(
        &All::new(),
        &lines,
        Answered::In,
        0,
        "lines",
        "No lines.",
        &(),
        |(_, n), title, mark, ()| {
            item(Title::new(title.clone()).facts(["Opens a page of its own"]))
                .opens(Go::Link(Place::Line(*n).href()))
                .draw(mark)
        },
        |(_, n)| format!("line-{n}"),
        |_, act: Msg| act,
    )
}

fn title(n: u32) -> String {
    format!("Line {n}")
}

fn tick() -> Effect {
    Effect::Timer {
        ask: Ask::Tick,
        after: TICK,
    }
}

fn heard(input: prosopon::Input<Never, Never, Ask, Never>) -> Option<Msg> {
    match input {
        prosopon::Input::Moved { hash } => Some(Msg::To(Place::read(&hash))),
        prosopon::Input::Answered { ask: Ask::Tick, .. } => Some(Msg::Ticked),
        prosopon::Input::Kept { .. } => None,
        prosopon::Input::Context(never)
        | prosopon::Input::Held { ask: never, .. }
        | prosopon::Input::Changed { ask: never, .. }
        | prosopon::Input::Heard { ask: never, .. }
        | prosopon::Input::Opened { ask: never }
        | prosopon::Input::Lost { ask: never } => match never {},
    }
}

impl Hosted for Lines {
    type Told = prosopon::Effect<Handle, Never, Never>;
    fn told(effect: Effect, ask: impl FnMut(Slot) -> Handle) -> Self::Told {
        prosopon::told(effect, ask)
    }

    type Input = prosopon::Input<Never, Handle, Handle, Handle, Beside>;
    fn input(input: Self::Input, ask: impl FnOnce(Handle) -> Option<Slot>) -> Option<Msg> {
        input.resolve(ask).and_then(|i| heard(i.bare()))
    }

    type Reply = Reply<Handle, Handle>;
    fn reply(
        reply: Self::Reply,
        text: Vec<u8>,
        ask: impl FnOnce(Handle) -> Option<Slot>,
    ) -> Option<Msg> {
        reply.resolve(ask).and_then(|r| heard(r.with(text)))
    }
}
