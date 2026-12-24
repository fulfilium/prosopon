//! A sheet's laws: presence, what a tap on the scrim does, the pull on the grabber, and one Escape.

use clocked::Runner;
use components::Tone;
use components::action_sheet::{Action, Actions, MOST, TooMany, action_sheet};
use components::gesture::{Events, Gesture, Velocity};
use components::laws::{draw_is_idempotent, menu_holds_its_items, thumb_size};
use components::layers::{Event, Layer, LayerId, Layers, Opener, Told};
use components::sheet::{Ev, Grab, Out, Seat};
use components::{Fold, Inset, Key, Share, Sheet, label};
use proptest::prelude::*;
use scene::{Point, Rect, Scene};
use viewtree::Attr::Data;
use viewtree::Node;
use viewtree::node::slot;

fn fold() -> impl Strategy<Value = Fold> {
    prop_oneof![Just(Fold::Shut), Just(Fold::Open)]
}

fn share() -> impl Strategy<Value = Share> {
    prop_oneof![
        Just(Share::EMPTY),
        Just(Share::FULL),
        (0u8..=100).prop_map(|n| Share::clamped(f64::from(n) / 100.0))
    ]
}

fn sheet(fold: Fold, shown: Share, inset: u8) -> Sheet {
    Sheet::new(
        LayerId("rename"),
        "Rename",
        fold,
        "rename-body",
        shown,
        Inset::clamped(f64::from(inset)),
        Opener::Field("name".into()),
    )
}

const SCREEN: Rect = Rect {
    x: 0.0,
    y: 0.0,
    w: 400.0,
    h: 800.0,
};
const HEIGHT: f32 = 300.0;

fn at(x: f32, y: f32) -> Point {
    Point { x, y }
}

proptest! {
    /// A sheet is drawn while its fold is open or it has any share of openness, so a closing sheet stays until it has
    /// gone; it claims regions exactly then.
    #[test]
    fn a_sheet_is_drawn_while_it_shows(fold in fold(), shown in share(), inset in 0u8..250) {
        let sheet = sheet(fold, shown, inset);
        let drawn = fold == Fold::Open || shown != Share::EMPTY;
        prop_assert_eq!(sheet.drawn((), || label("Two cups")).is_some(), drawn);
        let mut scene = Scene::<Ev, ()>::with_capacity(0, 2);
        sheet.claim(SCREEN, HEIGHT, &mut scene);
        prop_assert_eq!(scene.regions.is_empty(), !drawn);
    }

    /// A tap above the sheet is on the scrim and dismisses; a tap on the sheet's face, below its grabber, is on no region.
    #[test]
    fn a_tap_on_the_scrim_dismisses(percent in 1u8..=100, inset in 0u8..250, x in 0.0f32..400.0, y in 0.0f32..800.0) {
        let shown = Share::clamped(f64::from(percent) / 100.0);
        let sheet = sheet(Fold::Open, shown, inset);
        let mut scene = Scene::<Ev, ()>::with_capacity(0, 2);
        sheet.claim(SCREEN, HEIGHT, &mut scene);
        let top = 800.0 - f32::from(inset) - HEIGHT * f32::from(percent) / 100.0;
        let hit = scene.hit(at(x, y));
        if y < top {
            prop_assert_eq!(hit, Some(Ev::Dismiss));
        } else if y >= top + 44.0 {
            prop_assert_eq!(hit, None);
        }
    }

    /// A pull that begins on the grabber dismisses when let go past the threshold, and never stops part way: the pull is
    /// then idle, and a pull that began elsewhere is not one.
    #[test]
    fn a_pull_past_the_threshold_dismisses(by in 0.0f32..400.0, start_on_grabber in any::<bool>()) {
        let sheet = sheet(Fold::Open, Share::FULL, 0);
        let panel = sheet.panel(SCREEN, HEIGHT);
        let from = if start_on_grabber { at(200.0, panel.grabber.y + 10.0) } else { at(200.0, 10.0) };
        let mut runner = Runner::new(Events);
        let mut grab = Grab::default();
        let mut feed = |g: Gesture, grab: &mut Grab| runner.step(grab, (&panel, g));
        feed(Gesture::Drag { from, to: at(from.x, from.y + by) }, &mut grab);
        let out = feed(Gesture::Release { velocity: Velocity { x: 0.0, y: 0.0 } }, &mut grab);
        prop_assert_eq!(out, (start_on_grabber && by >= 0.4 * HEIGHT).then_some(Ev::Dismiss));
        prop_assert_eq!(grab, Grab::Idle);
    }

    /// The kit's laws over a sheet in each fold, and the sheet tells its page to shut with focus going back to its opener.
    #[test]
    fn a_sheet_obeys_the_laws(fold in fold(), inset in 0u8..250) {
        // A shut sheet is drawn while it is closing.
        let sheet = sheet(fold, Share::clamped(0.5), inset);
        let view = || slot(sheet.drawn(Ev::Flip, || label("Two cups")));
        draw_is_idempotent(view);
        thumb_size(&view());
        // The header's press is its one handler.
        let flips = view().answers("");
        prop_assert_eq!(&flips, &vec![Ev::Flip]);
        let outs = sheet.step(flips[0]);
        match fold {
            Fold::Open => prop_assert_eq!(
                outs,
                vec![Out::Became(Fold::Shut), Out::Focus(Opener::Field("name".into()))]
            ),
            Fold::Shut => prop_assert_eq!(outs, vec![Out::Became(Fold::Open)]),
        }
    }

    /// One Escape closes the top layer and nothing else: the sheet beneath, its fold and its focus are as they were,
    /// and a toast above takes none of it.
    #[test]
    fn one_escape_closes_the_top_layer_only(count in 2usize..4, toast in any::<bool>()) {
        const IDS: [LayerId; 3] = [LayerId("a"), LayerId("b"), LayerId("c")];
        let mut layers = Layers::<Seat, (), 4>::new(Seat::default, |(), _| Some(()));
        let mut runner = Runner::new(Events);
        let mut step = |layers: &mut Layers<Seat, (), 4>, e| runner.step(layers, (&(), e));
        for id in &IDS[..count] {
            step(&mut layers, Event::Push(*id, Layer::Modal(Opener::Field(id.0.into()))));
        }
        if toast {
            step(&mut layers, Event::Push(LayerId("toast"), Layer::Floating));
        }
        let before = layers.order();
        let head = IDS[count - 1];
        let told = step(&mut layers, Event::Key(Key::Escape));
        prop_assert_eq!(told, Told::Layer(head, Some(Ev::Dismiss)));
        // The page takes the head's own answer: its sheet shuts, and the layer goes.
        let open = Sheet::new(LayerId("t"), "t", Fold::Open, "t", Share::FULL, Inset::NONE, Opener::Field(head.0.into()));
        let outs = open.step(Ev::Dismiss);
        prop_assert_eq!(&outs[0], &Out::Became(Fold::Shut));
        let told = step(&mut layers, Event::Remove(head));
        prop_assert_eq!(told, Told::Focus(Opener::Field(head.0.into())));
        let mut want = before;
        want.retain(|id| *id != head);
        prop_assert_eq!(layers.order(), want);
        prop_assert_eq!(layers.head(), Some(IDS[count - 2]));
    }
}

fn actions(n: usize) -> Actions<usize> {
    let make = |i: usize| {
        Action::new(
            format!("Action {i}"),
            if i == 0 {
                Tone::Destructive
            } else {
                Tone::Quiet
            },
            i,
        )
    };
    Actions::new(make(0), (1..n).map(make).collect()).expect("one to five")
}

fn sheet_of(fold: Fold) -> Sheet {
    Sheet::new(
        LayerId("note"),
        "Note",
        fold,
        "note-actions",
        Share::clamped(0.5),
        Inset::NONE,
        Opener::Page,
    )
}

/// What the page says for a press on an action sheet: a pick of an action's value, or the sheet's own shutting.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Said {
    Pick(usize),
    Shut,
}

proptest! {
    /// The kit's laws over an action sheet of one to five actions, whose menu holds each as a menu item; the header is the
    /// first handler and each action's follows in order, sending its own value.
    #[test]
    fn an_action_sheet_obeys_the_laws(n in 1usize..=MOST, fold in fold()) {
        let (sheet, actions) = (sheet_of(fold), actions(n));
        let view = || action_sheet(&sheet, &actions, |i| Said::Pick(*i), Said::Shut);
        draw_is_idempotent(view);
        thumb_size(&view());
        let said = view().answers("");
        match fold {
            Fold::Open => {
                menu_holds_its_items(&view(), n);
                let picks: Vec<Said> = (0..n).map(Said::Pick).collect();
                prop_assert_eq!(said[0].clone(), Said::Shut);
                prop_assert_eq!(&said[1..], &picks[..]);
            }
            Fold::Shut => prop_assert_eq!(said, vec![Said::Shut]),
        }
    }
}

/// A question's last answer is the one that changes nothing, whatever the actions over it are.
#[test]
fn a_question_ends_in_the_answer_that_changes_nothing() {
    for n in 1..=MOST {
        let asked = actions(n).asked("It goes for everyone.", "Keep it");
        let view = action_sheet(
            &sheet_of(Fold::Open),
            &asked,
            |i| Said::Pick(*i),
            Said::Shut,
        );
        menu_holds_its_items(&view, n + 1);
        assert_eq!(view.answers("").last(), Some(&Said::Shut));
    }
}

#[test]
fn six_actions_are_too_many() {
    let make = |i: usize| Action::new("x", Tone::Quiet, i);
    assert_eq!(
        Actions::new(make(0), (1..6).map(make).collect()).err(),
        Some(TooMany(6))
    );
}

/// What the browser's layer host reads off a drawn sheet: its name, and the field that had focus before it opened.
#[test]
fn a_drawn_sheet_declares_its_layer_and_opener() {
    let attr = |opener: Opener, a| {
        let sheet = Sheet::new(
            LayerId("rename"),
            "Rename",
            Fold::Open,
            "rename-body",
            Share::FULL,
            Inset::NONE,
            opener,
        );
        match sheet
            .drawn((), || label("Two cups"))
            .expect("an open sheet is drawn")
        {
            Node::Element(e) => e
                .attrs
                .iter()
                .find(|(k, _)| *k == a)
                .map(|(_, v)| v.clone()),
            other => panic!("the sheet's layer is an element, not {other:?}"),
        }
    };
    assert_eq!(attr(Opener::Page, Data("layer")).as_deref(), Some("rename"));
    assert_eq!(attr(Opener::Page, Data("opener")), None);
    assert_eq!(
        attr(Opener::Field("name".into()), Data("opener")).as_deref(),
        Some("name")
    );
}
