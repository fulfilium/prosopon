//! The behaviour and painting laws of `scene::laws`, on a panel of a level bar and two lines of text.

use clocked::laws::Counting;
use clocked::{Clock, Periodic, Runner};
use proptest::prelude::*;
use scene::{Affine, Item, Place, Point, Rect, Scene, Time, Typeset, time};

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

struct Sixty;
impl Clock for Sixty {}
impl Periodic for Sixty {
    const RATE: u32 = 60;
}

struct Twice;
impl Clock for Twice {}
impl Periodic for Twice {
    const RATE: u32 = 120;
}

/// A time that is a multiple of 1/512 s, within a day. An `f64` adds and subtracts these without rounding.
fn exact<C: Clock>() -> impl Strategy<Value = Time<C>> {
    (0..86_400 * 512_u64).prop_map(|n| Time::from_nanos(n * 1_953_125))
}

/// Any nanosecond of a day.
fn any_time<C: Clock>() -> impl Strategy<Value = Time<C>> {
    (0..86_400_000_000_000_u64).prop_map(Time::from_nanos)
}

// `time` stands for every behaviour in the laws of the move: any other is `time` mapped.
proptest! {
    #[test]
    fn a_tick_at_60_hz_is_every_second_tick_at_120_hz_of_a_clock_that_began_with_it(n in 1..100_000_usize) {
        let one = Runner::new(Sixty).block(n).into_iter().next_back().map(Time::of);
        let two = Runner::new(Twice).block(2 * n - 1).into_iter().next_back().map(Time::of);
        prop_assert!(one.is_some());
        prop_assert_eq!(one.map(|t| t.across((Time::ZERO, Time::ZERO))), two);
    }

    #[test]
    fn a_time_there_and_back_is_the_time(t in exact::<Beat>(), a in exact::<Beat>(), b in exact::<Screen>()) {
        prop_assert_eq!(a.across((a, b)), b);
        prop_assert_eq!(t.across((a, b)).across((b, a)), t);
    }

    #[test]
    fn a_behaviour_there_and_back_is_the_behaviour(t in exact::<Beat>(), a in exact::<Beat>(), b in exact::<Screen>()) {
        prop_assert_eq!(time::<Beat>().across((a, b)).across((b, a)).at(t), time::<Beat>().at(t));
    }

    #[test]
    fn a_sample_after_the_move_is_the_sample_before_it(t in exact::<Beat>(), a in exact::<Beat>(), b in exact::<Screen>()) {
        prop_assert_eq!(time::<Beat>().across((a, b)).at(t.across((a, b))), time::<Beat>().at(t));
    }

    #[test]
    fn there_and_back_loses_less_than_a_nanosecond_in_a_day(t in any_time::<Beat>(), a in any_time::<Beat>(), b in any_time::<Screen>()) {
        let back = t.across((a, b)).across((b, a));
        prop_assert!((back.seconds() - t.seconds()).abs() < 1e-9);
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
