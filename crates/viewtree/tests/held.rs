//! The law that makes the held map safe: what waits, released, takes the model where hearing every
//! message in the order it came would, for a program whose readings each replace their source's
//! state. The program also has a change (a stream frame), which no later message stands for.

use proptest::prelude::*;
use viewtree::node::{el, text};
use viewtree::{Node, Program, Runtime, Source, Tag};

#[derive(Clone, Debug)]
enum Msg {
    /// The whole state of source `0`, or of the context.
    Reading(Option<u8>, u8),
    /// A stream's frame: one more on the count, and an effect that carries the first slot's state.
    Frame,
    /// A handler that adds to what its source said before, where it should replace: it breaks the
    /// requirement on `holds`, and the law catches it.
    Tally,
}

#[derive(Clone, Debug, PartialEq)]
struct Model {
    context: u8,
    slots: [u8; 3],
    frames: u32,
    tally: u32,
}

struct Toy;

impl Program for Toy {
    type Model = Model;
    type Msg = Msg;
    type Effect = u32;
    type Flags = ();
    type Slot = u8;
    type Sub = ();

    fn init((): ()) -> (Model, Vec<u32>) {
        (
            Model {
                context: 0,
                slots: [0; 3],
                frames: 0,
                tally: 0,
            },
            Vec::new(),
        )
    }

    fn update(model: &mut Model, msg: Msg) -> Vec<u32> {
        match msg {
            Msg::Reading(None, value) => model.context = value,
            Msg::Reading(Some(slot), value) => model.slots[usize::from(slot)] = value,
            Msg::Tally => model.tally += 1,
            Msg::Frame => {
                model.frames += 1;
                return vec![model.frames + u32::from(model.slots[0])];
            }
        }
        Vec::new()
    }

    fn view(model: &Model) -> Node<Msg> {
        let row = |name: &str, value: u32| {
            (
                name.to_string(),
                el(Tag::Li).child(text(value.to_string())).node(),
            )
        };
        el(Tag::Ul)
            .keyed([
                row("context", model.context.into()),
                row("a", model.slots[0].into()),
                row("b", model.slots[1].into()),
                row("c", model.slots[2].into()),
                row("frames", model.frames),
                row("tally", model.tally),
            ])
            .node()
    }

    fn holds(msg: &Msg) -> Option<Source<u8>> {
        match msg {
            Msg::Reading(Some(slot), _) => Some(Source::Slot(*slot)),
            Msg::Reading(None, _) | Msg::Tally => Some(Source::Context),
            Msg::Frame => None,
        }
    }
}

/// A runtime whose person sees every row, so a reading that moves one waits.
fn watching() -> Runtime<Toy> {
    let (mut rt, _) = Runtime::<Toy>::start(());
    drop(rt.look(&(1..=40).collect::<Vec<u32>>()));
    rt
}

fn msgs() -> impl Strategy<Value = Vec<Msg>> {
    proptest::collection::vec(
        prop_oneof![
            (proptest::option::of(0u8..3), any::<u8>()).prop_map(|(s, v)| Msg::Reading(s, v)),
            Just(Msg::Frame),
        ],
        0..12,
    )
}

proptest! {
    /// Releasing the held map and list reaches the model, and asks the effects, that hearing each
    /// message at once does.
    #[test]
    fn release_is_hearing_in_order(all in msgs()) {
        let (mut heard, _) = Runtime::<Toy>::start(());
        let mut asked = Vec::new();
        for msg in &all {
            asked.extend(heard.send(msg.clone()).effects);
        }

        let mut held = watching();
        let mut released = Vec::new();
        for msg in &all {
            released.extend(held.reading(msg.clone()).effects);
        }
        released.extend(held.apply().effects);

        prop_assert_eq!(held.waiting(), 0);
        prop_assert_eq!(held.model(), heard.model());
        prop_assert_eq!(released, asked);
    }
}

/// Two readings of one source whose handler adds: heard, both count; held, the newer stands for the
/// older and one counts. The law fails for such a handler, which is why `holds` states its requirement.
#[test]
fn an_accumulating_handler_breaks_the_law() {
    let (mut heard, _) = Runtime::<Toy>::start(());
    let mut held = watching();
    for _ in 0..2 {
        heard.send(Msg::Tally);
        held.reading(Msg::Tally);
    }
    assert_eq!(held.waiting(), 1);
    held.apply();
    assert_eq!(heard.model().tally, 2);
    assert_eq!(held.model().tally, 1);
}
