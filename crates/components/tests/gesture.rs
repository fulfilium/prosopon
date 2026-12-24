//! The laws of a press. The last test replays a recorded tape.

use clocked::Runner;
use components::gesture::{
    Events, Held, PointerEvent, PointerId, PressKey, Pressed, Recogniser, SLOP,
};
use proptest::prelude::*;
use scene::{Rect, Scene};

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

fn run(events: &[PointerEvent]) -> Vec<Option<Pressed>> {
    let scene = scene();
    let mut runner = Runner::new(Events);
    let mut machine = Recogniser::default();
    events
        .iter()
        .map(|&ev| runner.step(&mut machine, (&scene, ev)))
        .collect()
}

fn presses(out: &[Option<Pressed>]) -> usize {
    out.iter().flatten().count()
}

const P: PointerId = PointerId(1);

fn down(x: f32, y: f32) -> PointerEvent {
    PointerEvent::Down { pointer: P, x, y }
}
fn mv(x: f32, y: f32) -> PointerEvent {
    PointerEvent::Move { pointer: P, x, y }
}
fn up(x: f32, y: f32) -> PointerEvent {
    PointerEvent::Up { pointer: P, x, y }
}

/// A point within `SLOP` of the origin, by an offset in [-1, 1] of half of it.
fn near(origin: f32, k: f32) -> f32 {
    origin + k * SLOP * 0.5
}

proptest! {
    #[test]
    fn a_down_and_up_inside_with_small_moves_is_one_press(
        x in 50.0f32..150.0, y in 50.0f32..150.0,
        wander in proptest::collection::vec((-0.7f32..0.7, -0.7f32..0.7), 0..6),
    ) {
        let mut events = vec![down(x, y)];
        events.extend(wander.iter().map(|&(a, b)| mv(near(x, a), near(y, b))));
        events.push(up(x, y));
        let out = run(&events);
        prop_assert_eq!(presses(&out), 1);
        prop_assert_eq!(out.last().copied().flatten(), Some(Pressed));
    }

    // While the first pointer is down after a pull or a scroll, another one that goes down and lifts presses nothing.
    #[test]
    fn another_pointer_does_not_end_what_was_interrupted(
        x in 50.0f32..150.0, y in 50.0f32..150.0, scrolled in any::<bool>(), others in 1usize..4,
    ) {
        let second = PointerId(2);
        let interrupt = if scrolled { PointerEvent::Scroll } else { mv(x + SLOP * 2.0, y) };
        let mut events = vec![down(x, y), interrupt];
        for _ in 0..others {
            events.push(PointerEvent::Up { pointer: second, x, y });
            events.push(PointerEvent::Down { pointer: second, x, y });
        }
        events.push(PointerEvent::Up { pointer: second, x, y });
        prop_assert_eq!(presses(&run(&events)), 0);
        events.extend([up(x, y), down(x, y), up(x, y)]);
        prop_assert_eq!(presses(&run(&events)), 1);
    }

    // Whatever interrupts, and whatever follows it, there is no press.
    #[test]
    fn what_interrupts_a_press_leaves_none(
        x in 50.0f32..150.0, y in 50.0f32..150.0,
        wander in proptest::collection::vec((-0.7f32..0.7, -0.7f32..0.7), 0..4),
        interrupt in 0usize..5,
        after in proptest::collection::vec(0usize..2, 0..4),
    ) {
        let mut events = vec![down(x, y)];
        events.extend(wander.iter().map(|&(a, b)| mv(near(x, a), near(y, b))));
        events.push(match interrupt {
            0 => mv(x + SLOP * 2.0, y),
            1 => mv(-5.0, y),
            2 => PointerEvent::Scroll,
            3 => PointerEvent::Cancel { pointer: P },
            _ => PointerEvent::Down { pointer: PointerId(2), x, y },
        });
        events.extend(after.iter().map(|&k| if k == 0 { mv(x, y) } else { up(x, y) }));
        events.push(up(x, y));
        prop_assert_eq!(presses(&run(&events)), 0);
    }

    #[test]
    fn a_fresh_key_presses_and_a_repeat_does_not(enter in any::<bool>(), repeats in 0usize..5) {
        let key = if enter { PressKey::Enter } else { PressKey::Space };
        let mut events = vec![PointerEvent::Key { key, held: Held::Fresh }];
        events.extend((0..repeats).map(|_| PointerEvent::Key { key, held: Held::Repeating }));
        let out = run(&events);
        prop_assert_eq!(out.first().copied().flatten(), Some(Pressed));
        prop_assert!(out[1..].iter().all(Option::is_none));
    }
}

#[test]
fn a_second_pointer_cancels_the_first() {
    let second = PointerId(2);
    let out = run(&[
        down(100.0, 100.0),
        PointerEvent::Down {
            pointer: second,
            x: 100.0,
            y: 100.0,
        },
        PointerEvent::Up {
            pointer: second,
            x: 100.0,
            y: 100.0,
        },
        up(100.0, 100.0),
    ]);
    assert_eq!(presses(&out), 0);
}

/// Events as the edge sends them: a press, a pull past the slop that comes back, and a key held down.
const TAPE: &str = r#"[
  {"type":"Down","pointer":1,"x":40,"y":40},
  {"type":"Move","pointer":1,"x":42,"y":41},
  {"type":"Up","pointer":1,"x":42,"y":41},
  {"type":"Down","pointer":1,"x":40,"y":40},
  {"type":"Move","pointer":1,"x":80,"y":40},
  {"type":"Move","pointer":1,"x":120,"y":40},
  {"type":"Up","pointer":1,"x":40,"y":40},
  {"type":"Key","key":"Space","held":"Fresh"},
  {"type":"Key","key":"Space","held":"Repeating"}
]"#;

#[test]
fn a_recorded_tape_replays_to_its_presses() {
    let tape: Vec<PointerEvent> = serde_json::from_str(TAPE).expect("the tape is events");
    let pressed: Vec<usize> = run(&tape)
        .iter()
        .enumerate()
        .filter_map(|(at, press)| press.map(|Pressed| at))
        .collect();
    assert_eq!(pressed, [2, 7]);
}
