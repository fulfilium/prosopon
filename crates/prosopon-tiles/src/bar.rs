//! The line at the bottom and Home (`docs/windows.md`, "The parts").

use components::{Above, Can, Fold, Keyboard, Offers, Pressed, Verb, home, offers};
use prosopon::Never;
use serde::Serialize;
use viewtree::asks::Handle;
use viewtree::host::Hosted;
use viewtree::node::el;
use viewtree::{Node, Program, Stroke, Tag};

use tileshost::{Front, Press};

use crate::desk::{Act, Beside, Homes};
use crate::views::Sent;

const DONE: Verb = Verb::new("Done", &[Stroke::Char('d')]);
const NOT_DONE: Verb = Verb::new("Not done", &[Stroke::Char('d')]);
const ASK: Verb = Verb::new("Ask", &[Stroke::Char('a')]);

pub struct Bar;

#[derive(Debug, Clone)]
pub struct Model {
    beside: Beside,
    keys: Keyboard,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Beside(Box<Beside>),
    Done(u8),
    Ask,
    Press(Press),
    Keys(Pressed<Msg>),
    Sent,
}

/// What a press on the bar asks of the desk.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type")]
pub enum Does {
    Done {
        todo: u8,
    },
    Ask,
    /// A press on the desktop, which the host takes to its circuit.
    Press {
        press: Press,
    },
}

type Effect = prosopon::Effect<Sent, Does, Never>;

fn post(body: Does) -> Vec<Effect> {
    vec![prosopon::Effect::Post {
        ask: Sent::Sent,
        path: "/bar".into(),
        body,
    }]
}

/// What the application can do with the page in focus.
fn own(acts: &[Act]) -> Offers<Msg> {
    acts.iter().fold(Offers::default(), |all, act| {
        all.then(match act {
            Act::Done { todo, done: false } => offers![DONE => Can::now(Msg::Done(*todo))],
            Act::Done { todo, done: true } => offers![NOT_DONE => Can::now(Msg::Done(*todo))],
            Act::Ask => offers![ASK => Can::now(Msg::Ask)],
        })
    })
}

impl Program for Bar {
    type Model = Model;
    type Msg = Msg;
    type Effect = Effect;
    /// What it is told first, so it has its height before the windows are given their room.
    type Flags = Beside;
    type Slot = prosopon::Slot<Never, Sent, Never>;
    type Sub = viewtree::node::Never;

    fn init(beside: Beside) -> (Model, Vec<Effect>) {
        let keys = Keyboard::default();
        (Model { beside, keys }, Vec::new())
    }

    fn update(model: &mut Model, msg: Msg) -> Vec<Effect> {
        match msg {
            Msg::Beside(beside) => model.beside = *beside,
            Msg::Done(todo) => return post(Does::Done { todo }),
            Msg::Ask => return post(Does::Ask),
            Msg::Press(press) => return post(Does::Press { press }),
            Msg::Keys(pressed) => {
                if let Some(msg) = model.keys.heard(pressed) {
                    return Self::update(model, msg);
                }
            }
            Msg::Sent => {}
        }
        Vec::new()
    }

    fn view(model: &Model) -> Node<Msg> {
        let Beside { line, acts, homes } = &model.beside;
        let offers = own(acts).then(line.offers(Msg::Press));
        let above = match homes {
            Homes::Alone => Above::Nothing,
            Homes::Among { .. } => Above::Home,
        };
        model.keys.with_sheet(offers, Msg::Keys, |keys| {
            let home = match homes {
                Homes::Alone => None,
                Homes::Among {
                    applications,
                    open,
                    front,
                } => {
                    let over = match front {
                        Front::Windows => Fold::Shut,
                        Front::Home => Fold::Open,
                    };
                    let press = Msg::Press(Press::Home);
                    Some(home("Applications", applications, open, over, press))
                }
            };
            el(Tag::Div).child(line.line(keys, above)).child(home)
        })
    }
}

impl Hosted for Bar {
    type Told = prosopon::Effect<Handle, Does, Never>;

    fn told(
        effect: Effect,
        ask: impl FnMut(prosopon::Slot<Never, Sent, Never>) -> Handle,
    ) -> Self::Told {
        prosopon::told(effect, ask)
    }

    type Input = prosopon::Input<Beside, Handle, Handle, Handle, viewtree::Beside>;
    fn input(
        input: Self::Input,
        slot: impl FnOnce(Handle) -> Option<prosopon::Slot<Never, Sent, Never>>,
    ) -> Option<Msg> {
        match input.resolve(slot)? {
            prosopon::Input::Context(beside) => Some(Msg::Beside(Box::new(beside))),
            prosopon::Input::Answered {
                ask: Sent::Sent, ..
            } => Some(Msg::Sent),
            prosopon::Input::Moved { .. }
            | prosopon::Input::Kept {
                ask: Sent::Sent, ..
            } => None,
            prosopon::Input::Held { ask, .. }
            | prosopon::Input::Changed { ask, .. }
            | prosopon::Input::Heard { ask, .. }
            | prosopon::Input::Opened { ask }
            | prosopon::Input::Lost { ask } => match ask {},
        }
    }

    type Reply = prosopon::Reply<Handle, Handle>;
    fn reply(
        reply: Self::Reply,
        _: Vec<u8>,
        slot: impl FnOnce(Handle) -> Option<prosopon::Slot<Never, Sent, Never>>,
    ) -> Option<Msg> {
        reply.resolve(slot).map(|_| Msg::Sent)
    }
}
