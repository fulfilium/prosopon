use prosopon::{Never, Nothing, Reply, UNREAD};
use viewtree::host::Hosted;
use viewtree::{Handle, Node, Program, Subs};

use crate::model::Model;
use crate::msg::Msg;
use crate::{Ask, Effect, Reach, Sent, Stream, Wire};

type Input = prosopon::Input<Nothing, Never, Ask, Stream>;

pub struct Example;

impl Program for Example {
    type Model = Model;
    type Msg = Msg;
    type Effect = Effect;
    type Flags = Nothing;
    type Slot = crate::Slot;
    type Sub = prosopon::Sub<Never, Never>;

    fn init(Nothing {}: Nothing) -> (Model, Vec<Effect>) {
        Model::start(PERSON, wall_clock())
    }

    fn update(model: &mut Model, msg: Msg) -> Vec<Effect> {
        model.update(msg)
    }

    fn subscriptions(_: &Model) -> Subs<crate::Slot, Self::Sub> {
        let (slot, sub) = prosopon::stream(Stream::Store, STORE.to_owned());
        Subs::new().with(slot, sub)
    }

    fn view(model: &Model) -> Node<Msg> {
        model.view()
    }
}

/// Whose tasks these are.
const PERSON: &str = "ada";

/// The wall clock now, in ms since 1970.
#[cfg(target_arch = "wasm32")]
fn wall_clock() -> u64 {
    #[wasm_bindgen::prelude::wasm_bindgen]
    extern "C" {
        #[wasm_bindgen::prelude::wasm_bindgen(js_namespace = Date, js_name = now)]
        fn now() -> f64;
    }
    // The browser's clock is a whole number of ms, far from either end of f64's range.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let ms = now() as u64;
    ms
}

/// The wall clock now, in ms since 1970.
#[cfg(not(target_arch = "wasm32"))]
fn wall_clock() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(0))
}

/// Where the box streams the store from.
const STORE: &str = "/store/stream";

/// An input says nothing to this program but an answer, a frame of the store, and whether the stream is open.
fn heard(input: Input) -> Option<Msg> {
    match input {
        Input::Answered { ask, answer } => Some(Msg::Answered(ask, answer)),
        Input::Heard {
            ask: Stream::Store,
            frame,
            ..
        } => Some(Msg::Store(
            prodrome_json::from_slice(frame.as_bytes()).map_err(|e| format!("{UNREAD} ({e})")),
        )),
        Input::Opened { ask: Stream::Store } => Some(Msg::Reach(Reach::Online)),
        Input::Lost { ask: Stream::Store } => Some(Msg::Reach(Reach::Offline)),
        Input::Context(Nothing {}) => None,
        Input::Held { ask, .. } => match ask {},
    }
}

impl Hosted for Example {
    type Told = prosopon::Effect<Handle, Sent, Never>;
    fn told(effect: Effect, ask: impl FnMut(crate::Slot) -> Handle) -> Self::Told {
        prosopon::told(effect, ask)
    }

    type Input = Wire;
    fn input(input: Wire, ask: impl FnOnce(Handle) -> Option<crate::Slot>) -> Option<Msg> {
        input.resolve(ask).and_then(|i| heard(i.bare()))
    }

    type Reply = Reply<Handle, Handle>;
    fn reply(
        reply: Self::Reply,
        text: Vec<u8>,
        ask: impl FnOnce(Handle) -> Option<crate::Slot>,
    ) -> Option<Msg> {
        reply.resolve(ask).and_then(|r| heard(r.with(text)))
    }
}
