//! The laws of the browser's stack of layers: what it hears is parsed once, and what it answers follows `Layers`.

use clocked::laws::{self, Recorded};
use clocked::{Events, Readout, Runner};
use components::layers::{Key, LayerId, Opener};
use components::stack::{Heard, Named, Next, Stack};
use proptest::prelude::*;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
enum Pane {
    Add,
    Find,
    More,
}

impl Named for Pane {
    const ALL: &'static [Pane] = &[Pane::Add, Pane::Find, Pane::More];
    fn id(self) -> LayerId {
        LayerId(match self {
            Pane::Add => "add",
            Pane::Find => "find",
            Pane::More => "more",
        })
    }
}

type Panes = Stack<Pane, 3>;

fn opened(layer: Pane, opener: Opener) -> Heard<Pane> {
    Heard::Opened { layer, opener }
}

fn field(name: &str) -> Opener {
    Opener::Field(name.to_owned())
}

fn pane() -> impl Strategy<Value = Pane> {
    prop::sample::select(Pane::ALL.to_vec())
}

fn heard() -> impl Strategy<Value = Heard<Pane>> {
    prop_oneof![
        pane().prop_map(|p| opened(p, Opener::Page)),
        pane().prop_map(|layer| Heard::Closed { layer }),
        Just(Heard::Key { key: Key::Escape }),
        Just(Heard::Key { key: Key::Tab }),
        Just(Heard::Scrim),
    ]
}

#[test]
fn the_browsers_spelling_is_the_wire() {
    let e: Heard<Pane> = serde_json::from_str(
        r#"{"type":"Opened","layer":"add","opener":{"type":"Field","name":"title"}}"#,
    )
    .expect("an opened layer parses");
    assert_eq!(e, opened(Pane::Add, field("title")));
    let e: Heard<Pane> =
        serde_json::from_str(r#"{"type":"Opened","layer":"add","opener":{"type":"Page"}}"#)
            .expect("a page opener parses");
    assert_eq!(e, opened(Pane::Add, Opener::Page));
}

#[test]
fn a_layer_the_application_does_not_list_is_refused_at_the_edge() {
    let e = serde_json::from_str::<Heard<Pane>>(r#"{"type":"Closed","layer":"ghost"}"#);
    assert!(e.is_err());
}

#[test]
fn escape_and_the_scrim_ask_the_head_to_shut() {
    for ask in [Heard::Key { key: Key::Escape }, Heard::Scrim] {
        let (mut s, mut events) = (Panes::default(), Runner::new(Events));
        events.step(&mut s, opened(Pane::Add, Opener::Page));
        events.step(&mut s, opened(Pane::Find, field("q")));
        assert_eq!(
            events.step(&mut s, ask),
            Next::Dismiss { layer: Pane::Find }
        );
    }
}

#[test]
fn the_head_going_gives_focus_back_and_another_gives_none() {
    let (mut s, mut events) = (Panes::default(), Runner::new(Events));
    events.step(&mut s, opened(Pane::Add, field("title")));
    events.step(&mut s, opened(Pane::Find, field("q")));
    assert_eq!(
        events.step(&mut s, Heard::Closed { layer: Pane::Add }),
        Next::Nothing
    );
    assert_eq!(
        events.step(&mut s, Heard::Closed { layer: Pane::Find }),
        Next::Focus { opener: field("q") }
    );
    assert!(s.reading().layers.is_empty());
}

proptest! {
    /// The reading is the layers pushed and not yet gone, newest first, whatever the browser says in whatever order.
    #[test]
    fn the_reading_holds_each_layer_once_and_only_while_it_is_up(told in prop::collection::vec(heard(), 0..40)) {
        let (mut s, mut events) = (Panes::default(), Runner::new(Events));
        let mut up: Vec<Pane> = Vec::new();
        for e in told {
            match &e {
                Heard::Opened { layer, .. } if !up.contains(layer) => up.insert(0, *layer),
                Heard::Closed { layer } => up.retain(|p| p != layer),
                _ => {}
            }
            events.step(&mut s, e);
        }
        prop_assert_eq!(s.reading().layers, up);
    }
    #[test]
    fn the_stack_is_a_machine(told in prop::collection::vec(heard(), 0..20)) {
        laws::reading_is_pure(Panes::default, 2, &told);
        let (mut s, mut events) = (Panes::default(), Runner::new(Events));
        let tape: Vec<_> = told
            .into_iter()
            .map(|input| Recorded { output: events.step(&mut s, input.clone()), observed: s.reading(), input })
            .collect();
        laws::replay_is_exact(Panes::default, Panes::reading, &tape);
    }
}
