//! A counter: a model, what happens to it, and its view. `nix run .#prosopon-counter` serves it; change a word below and
//! run that again.
#![forbid(unsafe_code)]

use components::{Go, button, label};
use viewtree::node::{Never, Tag, el};
use viewtree::{Node, Program};

/// The program.
pub struct Counter;

/// What happens: the button is pressed.
#[derive(Clone)]
pub enum Msg {
    Add,
}

impl Program for Counter {
    type Model = u64;
    type Msg = Msg;
    // It asks nothing of its host and listens to nothing.
    type Effect = Never;
    type Flags = ();
    type Slot = Never;
    type Sub = Never;

    fn init((): ()) -> (u64, Vec<Never>) {
        (0, Vec::new())
    }

    fn update(count: &mut u64, msg: Msg) -> Vec<Never> {
        match msg {
            Msg::Add => *count += 1,
        }
        Vec::new()
    }

    fn view(count: &u64) -> Node<Msg> {
        el(Tag::Div)
            .child(label(count.to_string()))
            .child(button("Add one", Go::Act(Msg::Add)))
            .node()
    }
}

impl viewtree::host::Silent for Counter {}

#[cfg(target_arch = "wasm32")]
viewtree::export_element!(CounterPage = Counter);
