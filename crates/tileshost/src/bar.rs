//! The line at the bottom and Home (`docs/windows.md`, "The parts"), as a program.

use std::marker::PhantomData;

use components::{Application, Fold, Keyboard, Offers, Opened, Pressed, home};
use prodrome_json::{At, Claimed, FromJson, FromMembers, Obj, Refused, Unknown, View};
use prosopon::Never;
use serde::Serialize;
use ts_rs::TS;
use viewtree::asks::Handle;
use viewtree::host::Hosted;
use viewtree::node::el;
use viewtree::{Node, Program, Tag};

use crate::{Front, Offered, Press, Standing};

/// What the line is told: where the page in focus stands, what the application can do with it, and Home.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Beside<A> {
    pub line: Standing,
    pub acts: Vec<A>,
    pub homes: Homes,
}

// `#[derive(FromJson)]` refuses a generic type, so these are as it would write them.
impl<A: FromJson> FromMembers for Beside<A> {
    const CLAIMS: &'static [&'static str] = &["line", "acts", "homes"];

    fn read_in(object: Obj<'_>, view: View<'_>) -> Result<Self, Refused> {
        let mut slots = [None; 3];
        object.slots(Self::CLAIMS, &mut slots, Unknown::Pass, view)?;
        let [line, acts, homes] = slots;
        Ok(Beside {
            line: object.get(line, "line")?,
            acts: object.get(acts, "acts")?,
            homes: object.get(homes, "homes")?,
        })
    }
}

impl<A: FromJson> FromJson for Beside<A> {
    fn read(at: At<'_>) -> Result<Self, Refused> {
        Self::read_in(at.object()?, View::Whole(Claimed::Empty))
    }
}

/// Home, which a desktop with no applications to choose among has none of.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, prodrome_json::FromJson)]
#[serde(tag = "type")]
pub enum Homes {
    Alone,
    Among {
        /// The applications, in the order of the bar.
        applications: Vec<Application>,
        /// Every page that stands on the desktop, in sight or not.
        open: Vec<Opened>,
        front: Front,
    },
}

/// The program of the line, whose application offers the actions `A`.
pub struct Bar<A>(PhantomData<A>);

#[derive(Debug, Clone)]
pub struct Model<A> {
    beside: Beside<A>,
    keys: Keyboard,
}

#[derive(Debug, Clone)]
pub enum Msg<A> {
    Beside(Box<Beside<A>>),
    Act(A),
    Press(Press),
    Keys(Pressed<Msg<A>>),
    Sent,
}

/// What a press on the line asks of the host.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(tag = "type")]
pub enum Does<A> {
    /// An action of the application, which its desk performs.
    Act { act: A },
    /// A press on the desktop, which the host takes to its circuit.
    Press { press: Press },
}

/// The post of a press.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Sent {
    Sent,
}

viewtree::kinded!(Sent: Sent);

type Effect<A> = prosopon::Effect<Sent, Does<A>, Never>;
type Slot = prosopon::Slot<Never, Sent, Never>;

fn post<A>(body: Does<A>) -> Vec<Effect<A>> {
    vec![prosopon::Effect::Post {
        ask: Sent::Sent,
        path: "/bar".into(),
        body,
    }]
}

impl<A: Offered + FromJson + 'static> Program for Bar<A> {
    type Model = Model<A>;
    type Msg = Msg<A>;
    type Effect = Effect<A>;
    /// What it is told first, so it has its height before the windows are given their room.
    type Flags = Beside<A>;
    type Slot = Slot;
    type Sub = viewtree::node::Never;

    fn init(beside: Beside<A>) -> (Model<A>, Vec<Effect<A>>) {
        let keys = Keyboard::default();
        (Model { beside, keys }, Vec::new())
    }

    fn update(model: &mut Model<A>, msg: Msg<A>) -> Vec<Effect<A>> {
        match msg {
            Msg::Beside(beside) => model.beside = *beside,
            Msg::Act(act) => return post(Does::Act { act }),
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

    fn view(model: &Model<A>) -> Node<Msg<A>> {
        let Beside { line, acts, homes } = &model.beside;
        let own = acts.iter().fold(Offers::default(), |all, act| {
            all.then(act.offer(Msg::Act(act.clone())))
        });
        let offers = line.offers(own, Msg::Press);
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
            el(Tag::Div).child(line.line(keys)).child(home)
        })
    }
}

impl<A: Offered + FromJson + 'static> Hosted for Bar<A> {
    type Told = prosopon::Effect<Handle, Does<A>, Never>;

    fn told(effect: Effect<A>, ask: impl FnMut(Slot) -> Handle) -> Self::Told {
        prosopon::told(effect, ask)
    }

    type Input = prosopon::Input<Beside<A>, Handle, Handle, Handle, viewtree::Beside>;
    fn input(input: Self::Input, slot: impl FnOnce(Handle) -> Option<Slot>) -> Option<Msg<A>> {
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
        slot: impl FnOnce(Handle) -> Option<Slot>,
    ) -> Option<Msg<A>> {
        reply.resolve(slot).map(|_| Msg::Sent)
    }
}
