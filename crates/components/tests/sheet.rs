//! A sheet's laws: when it is drawn, what it tells its page, and one Escape.

use clocked::{Events, Runner};
use components::Tone;
use components::action_sheet::{Action, Actions, MOST, TooMany, action_sheet};
use components::laws::{draw_is_idempotent, menu_holds_its_items, thumb_size};
use components::layers::{Event, Layer, LayerId, Layers, Opener, Told};
use components::sheet::{Ev, Out, Seat};
use components::{Edge, Fold, Inset, Key, Sheet, label};
use proptest::prelude::*;
use viewtree::Attr::Data;
use viewtree::Node;
use viewtree::node::slot;

fn fold() -> impl Strategy<Value = Fold> {
    prop_oneof![Just(Fold::Shut), Just(Fold::Open)]
}

fn edge() -> impl Strategy<Value = Edge> {
    prop_oneof![
        (0u8..250).prop_map(|px| Edge::Foot(Inset::clamped(f64::from(px)))),
        Just(Edge::Head)
    ]
}

fn sheet(fold: Fold, edge: Edge) -> Sheet {
    Sheet::new(
        LayerId("rename"),
        "Rename",
        fold,
        "rename-body",
        edge,
        Opener::Field("name".into()),
    )
}

proptest! {
    /// A sheet is drawn exactly while its fold is open, and then the kit's laws hold over it. It tells its page to shut,
    /// with focus going back to its opener.
    #[test]
    fn a_sheet_obeys_the_laws(fold in fold(), edge in edge()) {
        let sheet = sheet(fold, edge);
        let view = || slot(sheet.drawn(Ev::Flip, || label("Two cups")));
        prop_assert_eq!(sheet.drawn((), || label("Two cups")).is_some(), fold == Fold::Open);
        draw_is_idempotent(view);
        thumb_size(&view());
        match fold {
            // The header's press is its one handler.
            Fold::Open => {
                prop_assert_eq!(view().answers(""), vec![Ev::Flip]);
                prop_assert_eq!(
                    sheet.step(Ev::Flip),
                    vec![Out::Became(Fold::Shut), Out::Focus(Opener::Field("name".into()))]
                );
            }
            Fold::Shut => {
                prop_assert_eq!(view().answers(""), vec![]);
                prop_assert_eq!(sheet.step(Ev::Flip), vec![Out::Became(Fold::Open)]);
            }
        }
    }

    /// One Escape closes the top layer and nothing else: the sheet beneath, its fold and its focus are as they were,
    /// and a toast above takes none of it.
    #[test]
    fn one_escape_closes_the_top_layer_only(count in 2usize..4, edge in edge(), toast in any::<bool>()) {
        const IDS: [LayerId; 3] = [LayerId("a"), LayerId("b"), LayerId("c")];
        let mut layers = Layers::<Seat, (), 4>::new(Seat::default, |(), _| Some(()));
        let mut runner = Runner::new(Events);
        let mut step = |layers: &mut Layers<Seat, (), 4>, e| runner.step(layers, (&(), e));
        for id in &IDS[..count] {
            step(&mut layers, Event::Push(*id, Layer::Focused(Opener::Field(id.0.into()))));
        }
        if toast {
            step(&mut layers, Event::Push(LayerId("toast"), Layer::Floating));
        }
        let before = layers.order();
        let head = IDS[count - 1];
        let told = step(&mut layers, Event::Key(Key::Escape));
        prop_assert_eq!(told, Told::Layer(head, Some(Ev::Dismiss)));
        // The page takes the head's own answer: its sheet shuts, and the layer goes.
        let open = Sheet::new(LayerId("t"), "t", Fold::Open, "t", edge, Opener::Field(head.0.into()));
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

fn sheet_of(fold: Fold, edge: Edge) -> Sheet {
    Sheet::new(
        LayerId("note"),
        "Note",
        fold,
        "note-actions",
        edge,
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
    fn an_action_sheet_obeys_the_laws(n in 1usize..=MOST, fold in fold(), edge in edge()) {
        let (sheet, actions) = (sheet_of(fold, edge), actions(n));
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
            Fold::Shut => prop_assert_eq!(said, vec![]),
        }
    }
}

/// A question's last answer is the one that changes nothing, whatever the actions over it are.
#[test]
fn a_question_ends_in_the_answer_that_changes_nothing() {
    for n in 1..=MOST {
        let asked = actions(n).asked("It goes for everyone.", "Keep it");
        let view = action_sheet(
            &sheet_of(Fold::Open, Edge::Head),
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
            Edge::Head,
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
