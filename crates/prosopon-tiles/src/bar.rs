//! Home, and what can be done with the page in focus, which stands where the line at the bottom will (`docs/windows.md`,
//! step 3).

use components::{Application, Count, Fold, Go, Listed, Opened, Panel, button, home, row};
use prosopon::Never;
use serde::Serialize;
use viewtree::asks::Handle;
use viewtree::host::Hosted;
use viewtree::{Node, Program};

use tileshost::Front;

use crate::desk::{Act, Beside, Few, Link};
use crate::views::Sent;

pub struct Bar;

#[derive(Debug, Clone)]
pub enum Msg {
    Beside(Beside),
    Done(u8),
    Ask,
    TakeOut,
    Home,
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
    TakeOut,
    /// A press on Home's button.
    Home,
}

type Effect = prosopon::Effect<Sent, Does, Never>;

fn post(body: Does) -> Vec<Effect> {
    vec![prosopon::Effect::Post {
        ask: Sent::Sent,
        path: "/bar".into(),
        body,
    }]
}

impl Program for Bar {
    type Model = Beside;
    type Msg = Msg;
    type Effect = Effect;
    /// What it is told first, so it has its height before the windows are given their room.
    type Flags = Beside;
    type Slot = prosopon::Slot<Never, Sent, Never>;
    type Sub = viewtree::node::Never;

    fn init(beside: Beside) -> (Beside, Vec<Effect>) {
        (beside, Vec::new())
    }

    fn update(model: &mut Beside, msg: Msg) -> Vec<Effect> {
        match msg {
            Msg::Beside(beside) => *model = beside,
            Msg::Done(todo) => return post(Does::Done { todo }),
            Msg::Ask => return post(Does::Ask),
            Msg::TakeOut => return post(Does::TakeOut),
            Msg::Home => return post(Does::Home),
            Msg::Sent => {}
        }
        Vec::new()
    }

    fn view(model: &Beside) -> Node<Msg> {
        let acts = model.acts.iter().map(|act| match act {
            Act::Done { todo, done } => {
                let words = if *done { "Not done" } else { "Done" };
                ("done", button(words, Go::Act(Msg::Done(*todo))))
            }
            Act::Ask => ("ask", button("Ask", Go::Act(Msg::Ask))),
            Act::TakeOut => ("out", button("Take out", Go::Act(Msg::TakeOut))),
        });
        let applications: Vec<Application> = model
            .applications
            .iter()
            .map(|a| {
                let panel = match &a.few {
                    Few::None => Panel::None,
                    Few::Things { count, things } => Panel::Things {
                        count: Count {
                            shown: count.to_string(),
                            said: format!("{count} in all"),
                        },
                        things: things.iter().map(listed).collect(),
                    },
                };
                Application {
                    name: a.page.name.clone(),
                    href: format!("#{}", a.page.address),
                    panel,
                }
            })
            .collect();
        let opened: Vec<Opened> = model
            .open
            .iter()
            .map(|o| Opened {
                under: format!("#{}", o.under),
                page: listed(&o.page),
            })
            .collect();
        let over = match model.front {
            Front::Windows => Fold::Shut,
            Front::Home => Fold::Open,
        };
        components::column([
            ("acts", row(acts)),
            (
                "home",
                home("Applications", &applications, &opened, over, Msg::Home),
            ),
        ])
    }
}

fn listed(link: &Link) -> Listed {
    Listed {
        name: link.name.clone(),
        href: format!("#{}", link.address),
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
            prosopon::Input::Context(beside) => Some(Msg::Beside(beside)),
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
