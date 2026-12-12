//! The six laws of the gesture. Each law over sequences is a property; law 4 replays a recorded tape.

use clocked::Runner;
use components::Settle;
use components::Share;
use components::gesture::{
    Events, Gesture, Held, PointerEvent, PointerId, PressKey, Recogniser, SLOP,
};
use proptest::prelude::*;
use scene::{Point, Rect, Scene};

type Scene1 = Scene<u8, ()>;

/// One target, `1`, on [0, 200) in both directions.
fn scene() -> Scene1 {
    let mut scene = Scene::with_capacity(0, 1);
    scene.regions.push((
        Rect {
            x: 0.0,
            y: 0.0,
            w: 200.0,
            h: 200.0,
        },
        1,
    ));
    scene
}

fn run(events: &[PointerEvent]) -> Vec<Option<Gesture>> {
    let scene = scene();
    let mut runner = Runner::new(Events);
    let mut machine = Recogniser::default();
    events
        .iter()
        .map(|&ev| runner.step(&mut machine, (&scene, ev)))
        .collect()
}

fn presses(out: &[Option<Gesture>]) -> usize {
    out.iter().filter(|g| **g == Some(Gesture::Press)).count()
}

const P: PointerId = PointerId(1);

fn down(x: f32, y: f32) -> PointerEvent {
    PointerEvent::Down {
        pointer: P,
        x,
        y,
        ms: 0,
    }
}
fn mv(x: f32, y: f32, ms: u64) -> PointerEvent {
    PointerEvent::Move {
        pointer: P,
        x,
        y,
        ms,
    }
}
fn up(x: f32, y: f32, ms: u64) -> PointerEvent {
    PointerEvent::Up {
        pointer: P,
        x,
        y,
        ms,
    }
}

/// A point within `SLOP` of the origin, by an offset in [-1, 1] of half of it.
fn near(origin: f32, k: f32) -> f32 {
    origin + k * SLOP * 0.5
}

proptest! {
    // Law 1.
    #[test]
    fn a_down_and_up_inside_with_small_moves_is_one_press(
        x in 50.0f32..150.0, y in 50.0f32..150.0,
        wander in proptest::collection::vec((-0.7f32..0.7, -0.7f32..0.7), 0..6),
    ) {
        let mut events = vec![down(x, y)];
        events.extend(wander.iter().zip(1u64..).map(|(&(a, b), ms)| mv(near(x, a), near(y, b), ms)));
        events.push(up(x, y, 9));
        let out = run(&events);
        prop_assert_eq!(presses(&out), 1);
        prop_assert_eq!(out.last().copied().flatten(), Some(Gesture::Press));
    }

    // Law 2: whatever interrupts, and whatever follows it, there is no press.
    #[test]
    fn what_interrupts_a_press_leaves_none(
        x in 50.0f32..150.0, y in 50.0f32..150.0,
        wander in proptest::collection::vec((-0.7f32..0.7, -0.7f32..0.7), 0..4),
        interrupt in 0usize..5,
        after in proptest::collection::vec(0usize..2, 0..4),
    ) {
        let mut events = vec![down(x, y)];
        events.extend(wander.iter().zip(1u64..).map(|(&(a, b), ms)| mv(near(x, a), near(y, b), ms)));
        events.push(match interrupt {
            0 => mv(x + SLOP * 2.0, y, 10),
            1 => mv(-5.0, y, 10),
            2 => PointerEvent::Scroll,
            3 => PointerEvent::Cancel { pointer: P },
            _ => PointerEvent::Down { pointer: PointerId(2), x, y, ms: 10 },
        });
        events.extend(after.iter().map(|&k| if k == 0 { mv(x, y, 11) } else { up(x, y, 12) }));
        events.push(up(x, y, 13));
        prop_assert_eq!(presses(&run(&events)), 0);
    }

    // Law 3.
    #[test]
    fn a_fresh_key_presses_and_a_repeat_does_not(enter in any::<bool>(), repeats in 0usize..5) {
        let key = if enter { PressKey::Enter } else { PressKey::Space };
        let mut events = vec![PointerEvent::Key { key, held: Held::Fresh }];
        events.extend((0..repeats).map(|_| PointerEvent::Key { key, held: Held::Repeating }));
        let out = run(&events);
        prop_assert_eq!(out.first().copied().flatten(), Some(Gesture::Press));
        prop_assert!(out[1..].iter().all(Option::is_none));
    }

    // Law 5, the first half: the driven value is the pointer, with no settle in between.
    #[test]
    fn a_drag_follows_the_pointer(path in proptest::collection::vec((0.0f32..200.0, 0.0f32..200.0), 1..8)) {
        let mut events = vec![down(100.0, 100.0)];
        events.extend(path.iter().zip(1u64..).map(|(&(x, y), ms)| mv(x, y, ms * 10)));
        let out = run(&events);
        for (&(x, y), gesture) in path.iter().zip(&out[1..]) {
            if let Some(Gesture::Drag { from, to }) = gesture {
                prop_assert_eq!((from.x, from.y), (100.0, 100.0));
                prop_assert_eq!((to.x, to.y), (x, y));
            }
        }
    }
}

// Law 5, the second half: on release the value passes to a `Settle`, which starts from where the drag left it.
#[test]
fn a_release_passes_the_value_to_a_settle() {
    let out = run(&[
        down(100.0, 100.0),
        mv(120.0, 100.0, 10),
        mv(140.0, 100.0, 20),
        up(140.0, 100.0, 30),
    ]);
    let Some(Gesture::Drag { to, .. }) = out[2] else {
        panic!("a drag, not {:?}", out[2])
    };
    let Some(Gesture::Release { velocity }) = out[3] else {
        panic!("a release, not {:?}", out[3])
    };
    assert!(
        (velocity.x - 2000.0).abs() < 1.0 && velocity.y == 0.0,
        "{velocity:?}"
    );
    let dragged = Share::clamped(f64::from(to.x) / 200.0);
    let mut settle = Settle::resting(dragged);
    settle.set(Share::clamped(1.0), 30, 200);
    assert_eq!(settle.shown(30), dragged);
    assert_eq!(settle.shown(230), Share::clamped(1.0));
}

// Law 6.
#[test]
fn a_second_pointer_cancels_the_first() {
    let second = PointerId(2);
    let out = run(&[
        down(100.0, 100.0),
        PointerEvent::Down {
            pointer: second,
            x: 100.0,
            y: 100.0,
            ms: 1,
        },
        PointerEvent::Up {
            pointer: second,
            x: 100.0,
            y: 100.0,
            ms: 2,
        },
        up(100.0, 100.0, 3),
    ]);
    assert_eq!(presses(&out), 0);
}

/// Law 4: a tape of events as the edge sends them. The same tape gives the same gestures on a machine made anew, and
/// they are these.
const TAPE: &str = r#"[
  {"type":"Down","pointer":1,"x":40,"y":40,"ms":0},
  {"type":"Move","pointer":1,"x":42,"y":41,"ms":16},
  {"type":"Up","pointer":1,"x":42,"y":41,"ms":90},
  {"type":"Down","pointer":1,"x":40,"y":40,"ms":500},
  {"type":"Move","pointer":1,"x":80,"y":40,"ms":516},
  {"type":"Move","pointer":1,"x":120,"y":40,"ms":532},
  {"type":"Up","pointer":1,"x":120,"y":40,"ms":548},
  {"type":"Key","key":"Space","held":"Fresh"},
  {"type":"Key","key":"Space","held":"Repeating"}
]"#;

#[test]
fn a_recorded_tape_replays_to_the_same_gestures() {
    let tape: Vec<PointerEvent> = serde_json::from_str(TAPE).expect("the tape is events");
    let first = run(&tape);
    assert_eq!(first, run(&tape));
    let p = |x, y| Point { x, y };
    let at = |g: &Option<Gesture>| match g {
        Some(Gesture::Release { velocity }) => Some(velocity.x.round()),
        _ => None,
    };
    assert_eq!(first[2], Some(Gesture::Press));
    assert_eq!(
        first[4],
        Some(Gesture::Drag {
            from: p(40.0, 40.0),
            to: p(80.0, 40.0)
        })
    );
    assert_eq!(
        first[5],
        Some(Gesture::Drag {
            from: p(40.0, 40.0),
            to: p(120.0, 40.0)
        })
    );
    assert_eq!(at(&first[6]), Some(2500.0));
    assert_eq!(first[7], Some(Gesture::Press));
    assert_eq!(first[8], None);
}
