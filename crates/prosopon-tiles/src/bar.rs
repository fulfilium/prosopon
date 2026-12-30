//! The window's bar: a button for each application, and "Beside…", which opens one in a pane of its own.

use components::layers::LayerId;
use components::stack::Named;
use components::{
    Action, Actions, Edge, Fold, Go, Here, Inset, Opener, Sheet, Tone, action_sheet, button,
    destinations, row,
};
use prodrome_json::FromJson;
use serde::{Deserialize, Serialize};
use tileshost::{App, Stands};
use viewtree::asks::Handle;
use viewtree::host::Hosted;
use viewtree::node::Never;
use viewtree::{Node, Program};

use crate::pane::Leaf;
use crate::told::{Asked, Effect, Told, around, asked};

const BESIDE: &str = "Beside…";

/// The one sheet the bar lifts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lifted {
    Beside,
}

impl Named for Lifted {
    const ALL: &'static [Lifted] = &[Lifted::Beside];

    fn id(self) -> LayerId {
        match self {
            Lifted::Beside => LayerId("beside"),
        }
    }
}

/// Every application, as the desk draws it.
#[derive(Debug, Clone, PartialEq, Eq, FromJson)]
pub struct Around {
    pub apps: Vec<App<Leaf>>,
}

#[derive(Debug, Clone)]
pub struct Model {
    apps: Vec<App<Leaf>>,
    beside: Fold,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Around(Around),
    Beside(Fold),
    Picked(String),
}

pub struct Bar;

impl Program for Bar {
    type Model = Model;
    type Msg = Msg;
    type Effect = Effect;
    type Flags = ();
    type Slot = Never;
    type Sub = Never;

    fn init((): ()) -> (Model, Vec<Effect>) {
        let beside = Fold::Shut;
        (
            Model {
                apps: Vec::new(),
                beside,
            },
            Vec::new(),
        )
    }

    fn update(model: &mut Model, msg: Msg) -> Vec<Effect> {
        match msg {
            Msg::Around(Around { apps }) => {
                // The sheet goes with its button, and does not open by itself when there is room again.
                if fitting(&apps).is_none() {
                    model.beside = Fold::Shut;
                }
                model.apps = apps;
            }
            Msg::Beside(fold) => model.beside = fold,
            Msg::Picked(href) => {
                model.beside = Fold::Shut;
                return vec![Effect::Go { href }];
            }
        }
        Vec::new()
    }

    fn view(model: &Model) -> Node<Msg> {
        let places = model.apps.iter().map(|app| {
            let here = match &app.stands {
                Stands::Focused => Here::Focused,
                Stands::Drawn => Here::Shown,
                Stands::Behind | Stands::Fits { .. } | Stands::Away => Here::Away,
            };
            (here, app.leaf.name.as_str().into(), app.to.clone())
        });
        let mut parts = vec![("applications", destinations("Applications", places))];
        // Where no pane fits beside the one in focus there is nothing to pick, so there is no button.
        if let Some(actions) = fitting(&model.apps) {
            parts.push(("beside", button(BESIDE, Go::Act(Msg::Beside(Fold::Open)))));
            parts.push((
                "sheet",
                action_sheet(
                    &Sheet::new(
                        Lifted::Beside.id(),
                        BESIDE,
                        model.beside,
                        "beside-body",
                        Edge::Foot(Inset::NONE),
                        Opener::Page,
                    ),
                    &actions,
                    |href: &String| Msg::Picked(href.clone()),
                    Msg::Beside(Fold::Shut),
                ),
            ));
        }
        row(parts)
    }
}

/// The applications with room for a pane of their own, each with the address of the desk that has it.
fn fitting(apps: &[App<Leaf>]) -> Option<Actions<String>> {
    let mut fits = apps.iter().filter_map(|app| match &app.stands {
        Stands::Fits { beside } => Some(Action::new(
            app.leaf.name.as_str(),
            Tone::Quiet,
            beside.clone(),
        )),
        Stands::Focused | Stands::Drawn | Stands::Behind | Stands::Away => None,
    });
    let first = fits.next()?;
    Actions::new(first, fits.collect()).ok()
}

impl Hosted for Bar {
    type Told = Asked;
    fn told(effect: Effect, _: impl FnMut(Never) -> Handle) -> Asked {
        asked(effect)
    }

    type Input = Told<Around>;
    fn input(input: Told<Around>, _: impl FnOnce(Handle) -> Option<Never>) -> Option<Msg> {
        around(input).map(Msg::Around)
    }

    type Reply = Never;
    fn reply(reply: Never, _: Vec<u8>, _: impl FnOnce(Handle) -> Option<Never>) -> Option<Msg> {
        match reply {}
    }
}
