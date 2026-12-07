use prosopon::{Never, Reply, answered};
use viewtree::host::Hosted;
use viewtree::{Handle, Node, Program, Subs};

use crate::address::Address;
use crate::ask::{Ask, Pages};
use crate::keys::{Key, Pressing};
use crate::model::Model;
use crate::msg::Msg;
use crate::{Effect, Slot, Wire};

type Input = prosopon::Input<Address, Never, Ask, Pressing>;

pub struct Slides;

impl Program for Slides {
    type Model = Model;
    type Msg = Msg;
    type Effect = Effect;
    type Flags = Address;
    type Slot = Slot;
    type Sub = prosopon::Sub<Never, Key>;

    fn init(address: Address) -> (Model, Vec<Effect>) {
        Model::start(address.number())
    }

    fn update(model: &mut Model, msg: Msg) -> Vec<Effect> {
        model.update(msg)
    }

    fn view(model: &Model) -> Node<Msg> {
        model.view()
    }

    fn subscriptions(model: &Model) -> Subs<Slot, Self::Sub> {
        [prosopon::keys(Pressing(model.shown()), Key::all())]
            .into_iter()
            .collect()
    }
}

/// The address says which slide, a key says what it does in the view it was pressed in, and the
/// answer about the pages is read into the deck here, once.
fn heard(input: Input) -> Option<Msg> {
    match input {
        Input::Context(address) => address.number().map(Msg::To),
        Input::Heard {
            ask: Pressing(shown),
            frame,
        } => Key::read(&frame).map(|key| key.means(shown)),
        Input::Answered {
            ask: Ask::Pages,
            answer,
        } => Some(match answered::<Pages>(answer).and_then(Pages::deck) {
            Ok(deck) => Msg::Opened(deck),
            Err(words) => Msg::Unread(words),
        }),
        Input::Held { ask, .. } => match ask {},
        Input::Opened { .. } | Input::Lost { .. } => None,
    }
}

impl Hosted for Slides {
    type Told = prosopon::Effect<Handle, Never, Never>;
    fn told(effect: Effect, ask: impl FnMut(Slot) -> Handle) -> Self::Told {
        prosopon::told(effect, ask)
    }

    type Input = Wire;
    fn input(input: Wire, ask: impl FnOnce(Handle) -> Option<Slot>) -> Option<Msg> {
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
