//! A step builds one view, the one it draws, and a reading builds one too, whether the Still gate takes it or holds it. A
//! reading that finds the page behind builds a second one, for the lists that wait. A hidden page builds none for
//! a reading, and one or two for a message of another kind that follows a reading.

use std::cell::Cell;
use viewtree::node::{el, text};
use viewtree::program::Hearing;
use viewtree::still::News;
use viewtree::{Covered, Node, Program, Runtime, Tag};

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
            .rows([(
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

/// A drawn page of the model `n`.
fn at(n: u32) -> Runtime<Counter> {
    let (mut rt, _) = Runtime::start(());
    rt.own(n);
    rt
}

#[test]
fn a_step_with_nothing_held_builds_only_the_view_it_draws() {
    let (mut rt, _) = Runtime::<Counter>::start(());
    let views = built(|| {
        for n in 1..=5 {
            rt.own(n);
            assert_eq!(rt.waiting(), 0);
            rt.look(None, &[]);
            assert_eq!(rt.waiting(), 0);
        }
    });
    assert_eq!(views, 5);
}

#[test]
fn a_reading_the_gate_takes_builds_one_view() {
    let (mut rt, _) = Runtime::<Counter>::start(());
    let views = built(|| {
        for n in 1..=5 {
            rt.hear(n, Hearing::Reading, &Covered::default()).0;
        }
    });
    assert_eq!(views, 5);
}

#[test]
fn readings_to_a_hidden_page_build_no_view_and_showing_it_builds_one() {
    for readings in [1, 100] {
        let (mut rt, _) = Runtime::<Counter>::start(());
        rt.hide();
        let hidden = built(|| {
            for n in 1..=readings {
                let (sent, _) = rt.hear(n, Hearing::Reading, &Covered::default());
                assert!(sent.patches.is_empty());
                rt.look(None, &[]);
                assert_eq!(rt.news(), News::None);
            }
        });
        assert_eq!(hidden, 0);
        assert_eq!(built(|| drop(rt.apply())), 1);
        assert_eq!(rt.fresh(), at(readings).fresh(), "the page of the newest");
        assert_eq!(built(|| drop(rt.apply())), 0);
    }
}

#[test]
fn a_page_hidden_and_shown_with_nothing_heard_builds_no_view() {
    let (mut rt, _) = Runtime::<Counter>::start(());
    let views = built(|| {
        rt.hide();
        assert!(rt.apply().is_empty());
    });
    assert_eq!(views, 0);
}

/// What the readings brought is counted before a message of the person's own is taken, which costs a view or two.
#[test]
fn a_message_of_the_persons_builds_a_view_on_a_hidden_page_only_after_a_reading() {
    let (mut rt, _) = Runtime::<Counter>::start(());
    rt.hide();
    let mut own = |n| built(|| drop(rt.own(n)));
    assert_eq!([own(1), own(2)], [0, 0]);
    rt.hear(3, Hearing::Reading, &Covered::default()).0;
    assert_eq!(built(|| drop(rt.own(4))), 2);
    assert_eq!(built(|| drop(rt.own(5))), 0);
    assert_eq!(built(|| drop(rt.apply())), 1);
}
