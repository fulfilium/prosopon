//! The kit that states "every press answers", over a program with two buttons: one adds to the count, one does nothing, and a third does nothing but is disabled, so no one can press it.
//! The kit names the second, by its place and its label, and no other.

use viewtree::node::{Place, Step, el, text};
use viewtree::{Attr, Node, On, Program, Tag, silent_presses};

#[derive(Clone)]
enum Msg {
    Add,
    Nothing,
}

struct Counter;

impl Program for Counter {
    type Model = u8;
    type Msg = Msg;
    type Effect = ();
    type Flags = ();
    type Slot = ();
    type Sub = ();
    type Cause = std::convert::Infallible;

    fn init((): ()) -> (u8, Vec<()>) {
        (0, Vec::new())
    }

    fn update(model: &mut u8, msg: Msg) -> Vec<()> {
        match msg {
            Msg::Add => *model += 1,
            Msg::Nothing => {}
        }
        Vec::new()
    }

    fn view(model: &u8) -> Node<Msg> {
        el(Tag::Div)
            .child(text(model.to_string()))
            .child(el(Tag::Button).click(Msg::Add).child("Add").node())
            .child(el(Tag::Button).click(Msg::Nothing).child("Idle").node())
            .child(
                el(Tag::Button)
                    .set(Attr::Disabled, true)
                    .click(Msg::Nothing)
                    .child("Off")
                    .node(),
            )
            .node()
    }
}

#[test]
fn only_the_press_that_changes_nothing_is_named() {
    let silent = silent_presses::<Counter>([("fresh", 0), ("late", 9)]);
    let at = |model: &str| {
        (
            model.to_owned(),
            Place(vec![
                Step {
                    tag: Tag::Div,
                    index: 0,
                },
                Step {
                    tag: Tag::Button,
                    index: 2,
                },
            ]),
            "Idle".to_owned(),
            On::Click,
        )
    };
    let named: Vec<_> = silent
        .iter()
        .map(|s| (s.model.clone(), s.place.clone(), s.label.clone(), s.on))
        .collect();
    assert_eq!(named, [at("fresh"), at("late")]);
    assert_eq!(
        silent[0].to_string(),
        "in model `fresh`, the click handler at `div:0 > button:2` (\"Idle\") changes nothing drawn and asks for no effect"
    );
}
