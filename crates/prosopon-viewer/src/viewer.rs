use prosopon::{Never, Reply};
use viewtree::host::Hosted;
use viewtree::{Handle, Node, Program};

use crate::model::{Model, Opening};
use crate::msg::{Location, Msg};
use crate::{Slot, Wire};
use prosopon_store::address::Fragment;
use prosopon_store::list::Row;
use prosopon_store::{Ask, Effect};

type Input = prosopon::Input<Location, Never, Ask, Never>;

pub struct Viewer;

impl Program for Viewer {
    type Model = Model;
    type Msg = Msg;
    type Effect = Effect;
    type Flags = Opening;
    type Slot = Slot;
    type Sub = prosopon::Sub<Never, Never>;
    type Cause = std::convert::Infallible;

    fn init(opening: Opening) -> (Model, Vec<Effect>) {
        Model::start(&opening)
    }

    fn update(model: &mut Model, msg: Msg) -> Vec<Effect> {
        model.update(msg)
    }

    fn view(model: &Model) -> Node<Msg> {
        model.view()
    }
}

/// An input says an answer, or that the address moved.
fn heard(input: Input) -> Msg {
    match input {
        Input::Answered { ask, answer } => Msg::Answered(ask, answer),
        Input::Context(Location { base, hash }) => {
            Msg::Moved(Fragment::read(&base, &hash).map(Box::new))
        }
        Input::Held { ask, .. }
        | Input::Heard { ask, .. }
        | Input::Opened { ask }
        | Input::Lost { ask } => match ask {},
    }
}

impl Hosted for Viewer {
    type Told = prosopon::Effect<Handle, Vec<Row>, Never>;
    fn told(effect: Effect, ask: impl FnMut(Slot) -> Handle) -> Self::Told {
        prosopon::told(effect, ask)
    }

    type Input = Wire;
    fn input(input: Wire, ask: impl FnOnce(Handle) -> Option<Slot>) -> Option<Msg> {
        input.resolve(ask).map(|i| heard(i.bare()))
    }

    type Reply = Reply<Handle, Handle>;
    fn reply(
        reply: Self::Reply,
        text: Vec<u8>,
        ask: impl FnOnce(Handle) -> Option<Slot>,
    ) -> Option<Msg> {
        reply.resolve(ask).map(|r| heard(r.with(text)))
    }
}
