//! The behaviour and painting laws of `scene::laws`, on a panel of a level bar and two lines of text.

use clocked::laws::Counting;
use clocked::{Clock, Periodic, Runner};
use scene::{Affine, Item, Place, Point, Rect, Scene, Typeset, time};

#[global_allocator]
static COUNTING: Counting = Counting;

struct Beat;
impl Clock for Beat {}
impl Periodic for Beat {
    const RATE: u32 = 48_000;
}

struct Screen;
impl Clock for Screen {}

struct Ink;
impl Clock for Ink {}

#[test]
fn a_level_and_a_sweep_sample_the_same_at_any_ticks() {
    let level = || time().map(|t| (-t.seconds()).exp());
    let sweep = || time().map(|t| (t.seconds() * 3.0).fract());
    for gaps in [
        vec![1; 2_000],
        vec![800; 60],
        (0..200).map(|n| 1 + n * 7_919 % 1_200).collect(),
    ] {
        scene::laws::sampling_commutes(
            || Runner::new(Beat),
            level,
            sweep,
            |level, sweep| (level * 2.0, sweep),
            &gaps,
        );
    }
}

/// A typesetter whose layer is the text itself, so that a layer shown for the wrong content is seen.
struct Plain;

impl Typeset for Plain {
    type Content = &'static str;
    type Layer = &'static str;
    fn typeset(&mut self, text: &'static str) -> &'static str {
        text
    }
}

/// The bar at `level`, the status over it and its unit under it.
fn panel(level: f32, status: &'static str) -> Scene<(), &'static str> {
    let text = |y, place, content| Item::Layer {
        at: Point { x: 0.0, y },
        place: Place(place),
        content,
    };
    let mut scene = Scene::with_capacity(3, 0);
    scene.items.extend([
        Item::Fill {
            to: Affine::turn(level),
            rect: Rect {
                x: 0.0,
                y: 10.0,
                w: level * 100.0,
                h: 4.0,
            },
            round: 2.0,
            rgba: 0x00ff_00ff,
        },
        text(0.0, 0, status),
        text(20.0, 1, "dB"),
    ]);
    scene
}

#[test]
fn a_panel_paints_as_fresh_with_a_typesetter_that_keeps_up_or_falls_behind() {
    let statuses = ["rest", "record", "play", "overdub", "stop"];
    let scenes: Vec<_> = (0..120_u8)
        .map(|n| {
            panel(
                f32::from(n % 10) / 10.0,
                statuses[usize::from(n / 3) % statuses.len()],
            )
        })
        .collect();
    scene::laws::painting_is_fresh::<_, _, _, _, 8, 16, 2>(
        Runner::new(Ink),
        Runner::new(Screen),
        || Plain,
        &scenes,
        |_| 1,
    );
    // Fewer slots than there are texts, and a layer every fourth frame.
    scene::laws::painting_is_fresh::<_, _, _, _, 2, 3, 2>(
        Runner::new(Ink),
        Runner::new(Screen),
        || Plain,
        &scenes,
        |n| usize::from(n % 4 == 3),
    );
}
