use prosopon::{Never, Reply, answered};
use viewtree::host::Hosted;
use viewtree::{Handle, Node, Program, Subs};

use crate::address::{Address, Located, Number, Sharing};
use crate::ask::{Ask, Own, Pages};
use crate::hearing::Hearing;
use crate::keys::Key;
use crate::model::Model;
use crate::msg::Msg;
use crate::{Effect, Slot, Wire};

type Input = prosopon::Input<Never, Never, Ask, Hearing>;

pub struct Slides;

impl Program for Slides {
    type Model = Model;
    type Msg = Msg;
    type Effect = Effect;
    type Flags = Address;
    type Slot = Slot;
    type Sub = prosopon::Sub<Never, Key>;

    fn init(address: Address) -> (Model, Vec<Effect>) {
        Model::start(&address)
    }

    fn update(model: &mut Model, msg: Msg) -> Vec<Effect> {
        model.update(msg)
    }

    fn view(model: &Model) -> Node<Msg> {
        model.view()
    }

    fn subscriptions(model: &Model) -> Subs<Slot, Self::Sub> {
        let keys = prosopon::keys(Hearing::Pressing(model.shown()), Key::all());
        match model.sharing() {
            Sharing::Alone => [keys].into_iter().collect(),
            Sharing::With(name) => [keys, prosopon::stream(Hearing::Place, name.stream())]
                .into_iter()
                .collect(),
        }
    }
}

/// The address says which slide, a key says what it does in the view it was pressed in, the
/// store says which place, and the answer about the pages is read into the deck here, once.
fn heard(input: Input) -> Option<Msg> {
    match input {
        Input::Moved { hash } => Located::read(&hash).map(|at| Msg::To(at.number)),
        Input::Context(never) => match never {},
        Input::Heard {
            ask: Hearing::Pressing(shown),
            frame,
            ..
        } => Key::read(&frame).map(|key| key.means(shown)),
        Input::Heard {
            ask: Hearing::Place,
            frame,
            ..
        } => Some(
            match prodrome_json::from_slice::<Number>(frame.as_bytes()) {
                Ok(number) => Msg::Stored(number),
                Err(e) => Msg::Failed(format!(
                    "the store sent a place that is not a slide number ({e})"
                )),
            },
        ),
        Input::Answered {
            ask: Ask::Pages(waits),
            answer,
        } => {
            let ((), pages) = waits.answered(answer);
            Some(match pages.and_then(Pages::deck) {
                Ok(deck) => Msg::Opened(deck),
                Err(words) => Msg::Failed(words),
            })
        }
        Input::Answered {
            ask: Ask::Said,
            answer,
        } => answered::<Number>(answer).err().map(Msg::Failed),
        Input::Lost {
            ask: Hearing::Place,
        } => Some(Msg::Failed(
            "lost the connection to the deck's place".to_owned(),
        )),
        Input::Held { ask, .. } => match ask {},
        Input::Kept { .. }
        | Input::Changed { .. }
        | Input::Opened { .. }
        | Input::Lost {
            ask: Hearing::Pressing(_),
        } => None,
    }
}

impl Hosted for Slides {
    type Told = prosopon::Effect<Handle, Number, Own<Handle>>;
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
