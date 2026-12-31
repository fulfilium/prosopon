//! The boundary of the two programs with their host. Each is told what is around it and asks for no answer.

use prosopon::{Input, Never, Slot};
use viewtree::asks::Handle;

/// What the program asks: to go to an address.
pub type Effect = prosopon::Effect<Never, Never, Never>;
/// That, as the host reads it.
pub type Asked = prosopon::Effect<Handle, Never, Never>;
/// What the host tells it: what is around it, `C`.
pub type Told<C> = Input<C, Never, Never, Never, viewtree::Beside>;

pub fn asked(effect: Effect) -> Asked {
    prosopon::told(effect, |slot: Slot<Never, Never, Never>| match slot {
        Slot::Held(ask) | Slot::Asked(ask) | Slot::Streamed(ask) => match ask {},
    })
}

/// What is around the program, where `input` says so.
pub fn around<C>(input: Told<C>) -> Option<C> {
    match input {
        Input::Context(around) => Some(around),
        // A tile's program keeps no place in the address: the desktop does.
        Input::Moved { .. } => None,
        Input::Answered { ask, .. }
        | Input::Kept { ask, .. }
        | Input::Held { ask, .. }
        | Input::Changed { ask, .. }
        | Input::Heard { ask, .. }
        | Input::Opened { ask }
        | Input::Lost { ask } => match ask {},
    }
}
