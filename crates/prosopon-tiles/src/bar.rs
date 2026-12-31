//! The window's bar: a button for each application.

use components::{Here, destinations};
use prodrome_json::FromJson;
use tiles::application;
use tileshost::{At, Name};
use viewtree::asks::Handle;
use viewtree::host::Hosted;
use viewtree::node::Never;
use viewtree::{Node, Program};

use crate::pane::{APPS, Leaf, Pane};
use crate::told::{Asked, Effect, Told, around, asked};

/// Every page that is open, as the desktop draws it.
#[derive(Debug, Clone, PartialEq, Eq, FromJson)]
pub struct Around {
    pub open: Vec<Name<Leaf>>,
}

pub struct Bar;

impl Program for Bar {
    type Model = Around;
    type Msg = Around;
    type Effect = Effect;
    type Flags = ();
    type Slot = Never;
    type Sub = Never;

    fn init((): ()) -> (Around, Vec<Effect>) {
        (Around { open: Vec::new() }, Vec::new())
    }

    fn update(model: &mut Around, around: Around) -> Vec<Effect> {
        *model = around;
        Vec::new()
    }

    fn view(model: &Around) -> Node<Around> {
        let places = APPS.iter().map(|app| {
            let here = here(&model.open, *app);
            (here, app.name().into(), app.link())
        });
        destinations("Applications", places)
    }
}

/// Where the pages of `app` are.
fn here(open: &[Name<Leaf>], app: Pane) -> Here {
    let its = |name: &&Name<Leaf>| application(&name.leaf.address) == app;
    let stands: Vec<At> = open.iter().filter(its).map(|name| name.at).collect();
    if stands.contains(&At::Focus) {
        Here::Focused
    } else if stands.contains(&At::Drawn) {
        Here::Shown
    } else {
        Here::Away
    }
}

impl Hosted for Bar {
    type Told = Asked;
    fn told(effect: Effect, _: impl FnMut(Never) -> Handle) -> Asked {
        asked(effect)
    }

    type Input = Told<Around>;
    fn input(input: Told<Around>, _: impl FnOnce(Handle) -> Option<Never>) -> Option<Around> {
        around(input)
    }

    type Reply = Never;
    fn reply(reply: Never, _: Vec<u8>, _: impl FnOnce(Handle) -> Option<Never>) -> Option<Around> {
        match reply {}
    }
}
