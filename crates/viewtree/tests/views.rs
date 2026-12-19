//! A step builds one view, the one it draws, and the Still gate builds another only for a reading that waits to be gated.

use std::cell::Cell;
use viewtree::node::{el, text};
use viewtree::{Node, Program, Runtime, Tag};

thread_local! {
    static VIEWS: Cell<u32> = const { Cell::new(0) };
}

struct Counter;

impl Program for Counter {
    type Model = u32;
    type Msg = u32;
    type Effect = ();
    type Flags = ();
    type Slot = ();
    type Sub = ();
    type Cause = ();

    fn init((): ()) -> (u32, Vec<()>) {
        (0, Vec::new())
    }

    fn update(model: &mut u32, msg: u32) -> Vec<()> {
        *model = msg;
        Vec::new()
    }

    fn view(model: &u32) -> Node<u32> {
        VIEWS.with(|n| n.set(n.get() + 1));
        el(Tag::Div)
            .keyed([(
                "row".to_string(),
                el(Tag::Li).child(text(model.to_string())).node(),
            )])
            .node()
    }
}

/// The views built by `run`.
fn built(run: impl FnOnce()) -> u32 {
    VIEWS.with(|n| n.set(0));
    run();
    VIEWS.with(Cell::get)
}

#[test]
fn a_step_with_nothing_held_builds_only_the_view_it_draws() {
    let (mut rt, _) = Runtime::<Counter>::start(());
    let views = built(|| {
        for n in 1..=5 {
            rt.own(n);
            assert_eq!(rt.waiting(), 0);
            rt.look(&[]);
            assert_eq!(rt.waiting(), 0);
        }
    });
    assert_eq!(views, 5);
}
