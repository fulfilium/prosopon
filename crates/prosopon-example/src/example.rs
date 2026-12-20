use prosopon::{Never, Nothing, Reply, UNREAD};
use std::collections::BTreeMap;
use viewtree::host::Hosted;
use viewtree::{Covered, Handle, Node, Program, Subs, Turn};

use crate::model::Model;
use crate::msg::Msg;
use crate::{Act, Ask, Effect, Stream, Wire};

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
        Model::start()
    }

    fn update(model: &mut Model, msg: Msg) -> Vec<Effect> {
        model.update(msg)
    }

    fn subscriptions(_: &Model) -> Subs<crate::Slot, Self::Sub> {
        let (slot, sub) = prosopon::stream(Stream::Tasks, TASKS.to_owned());
        Subs::new().with(slot, sub)
    }

    fn view(model: &Model) -> Node<Msg> {
        model.view()
    }
}

/// Where the box streams the tasks from.
const TASKS: &str = "/tasks/stream";

/// An input says nothing to this program but an answer, and a frame of the tasks.
fn heard(input: Input) -> Option<Msg> {
    match input {
        Input::Answered { ask, answer } => Some(Msg::Answered(ask, answer)),
        Input::Heard {
            ask: Stream::Tasks,
            frame,
        } => Some(Msg::Tasks(
            prodrome_json::from_slice(frame.as_bytes()).map_err(|e| format!("{UNREAD} ({e})")),
        )),
        Input::Context(Nothing {})
        | Input::Opened { ask: Stream::Tasks }
        | Input::Lost { ask: Stream::Tasks } => None,
        Input::Held { ask, .. } => match ask {},
    }
}

impl Hosted for Example {
    type Told = prosopon::Effect<Handle, Act, Never>;
    fn told(effect: Effect, ask: impl FnMut(crate::Slot) -> Handle) -> Self::Told {
        prosopon::told(effect, ask)
    }

    /// A frame of the tasks holds the writes of the objects it names, which the box sealed for the person's acts, and
    /// ends them: the stream serves one state, so what it holds now it holds for good.
    fn covered(msg: &Msg, pending: &BTreeMap<Turn, &str>) -> Covered {
        match msg {
            Msg::Tasks(Ok(frame)) => {
                let held: std::collections::BTreeSet<Turn> = pending
                    .iter()
                    .filter(|(_, object)| frame.ends.iter().any(|end| end == *object))
                    .map(|(turn, _)| *turn)
                    .collect();
                Covered {
                    includes: held.clone(),
                    ends: held,
                }
            }
            Msg::Tasks(Err(_))
            | Msg::Increment
            | Msg::Decrement
            | Msg::AddRow
            | Msg::Row(..)
            | Msg::Take(_)
            | Msg::Undo(_)
            | Msg::Answered(..) => Covered::default(),
        }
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
