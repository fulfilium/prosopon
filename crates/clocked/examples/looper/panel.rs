//! The looper's panel as a scene: four buttons, each a fill, a typeset label and a region; the take's mode as a
//! typeset line; the meter and the play head as behaviours of the looper's last reading, sampled at the frame's time.
//! Its labels are typeset by [`Boxes`], a stand-in for Typst that sets each character as a box.

use clocked::{Clock, Periodic};
use scene::{Behaviour, Item, Place, Point, Rect, Scene, Time, Typeset, time};

use super::{Audio, DECAY, Mode, Press, Reading, TAPE};

/// The typesetter's clock: a tick each time it may typeset one layer.
pub struct Typing;
impl Clock for Typing {}

/// The looper's reading, and the time of the tick it was read at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seen {
    pub at: Time,
    pub reading: Reading,
}

impl Seen {
    pub const REST: Seen = Seen {
        at: Time::ZERO,
        reading: Reading::REST,
    };
}

/// The panel's buttons, one a press. Each stands in its press's column and labels it at the place of that number.
pub const BUTTONS: [Press; 4] = [Press::Record, Press::Stop, Press::Overdub, Press::Play];

/// Where the mode's line is typeset.
const STATUS: Place = Place(BUTTONS.len());

/// The places a frame draws a layer at.
pub const PLACES: usize = BUTTONS.len() + 1;

/// The width of the meter and of the take under the play head.
const WIDE: f32 = 300.0;

#[allow(clippy::cast_precision_loss)]
fn button(press: Press) -> Rect {
    Rect {
        x: 12.0 + 76.0 * press as usize as f32,
        y: 12.0,
        w: 70.0,
        h: 24.0,
    }
}

/// The middle of `press`'s button, where the tests' pointer presses it.
#[cfg(test)]
#[must_use]
pub fn centre(press: Press) -> Point {
    let rect = button(press);
    Point {
        x: rect.x + rect.w / 2.0,
        y: rect.y + rect.h / 2.0,
    }
}

/// The samples from `seen` to `t`, none before it.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn samples(seen: Seen, t: Time) -> usize {
    ((t.seconds() - seen.at.seconds()) * f64::from(Audio::RATE)).max(0.0) as usize
}

/// The meter's level at each time: the level read, falling as the meter falls each sample, as if nothing louder came.
#[allow(clippy::cast_precision_loss)]
pub fn meter(seen: Seen) -> Behaviour<impl Fn(Time) -> f32> {
    time().map(move |t| seen.reading.level * DECAY.powf(samples(seen, t) as f32))
}

/// The play head at each time, as a fraction of the take: it runs on from where the take was read, round the loop
/// while playing, toward the tape's end while recording, and stays at the start when there is nothing to play.
#[allow(clippy::cast_precision_loss)]
pub fn head(seen: Seen) -> Behaviour<impl Fn(Time) -> f32> {
    time().map(move |t| {
        let ran = samples(seen, t);
        match seen.reading.mode {
            Mode::Playing { len, at } | Mode::Overdubbing { len, at } => {
                ((at + ran) % len) as f32 / len as f32
            }
            Mode::Recording { len } => (len + ran).min(TAPE) as f32 / TAPE as f32,
            Mode::Empty | Mode::Stopped { .. } => 0.0,
        }
    })
}

fn label(press: Press) -> &'static str {
    match press {
        Press::Record => "record",
        Press::Stop => "stop",
        Press::Overdub => "overdub",
        Press::Play => "play",
    }
}

fn name(mode: Mode) -> &'static str {
    match mode {
        Mode::Empty => "empty",
        Mode::Recording { .. } => "recording",
        Mode::Stopped { .. } => "stopped",
        Mode::Playing { .. } => "playing",
        Mode::Overdubbing { .. } => "overdubbing",
    }
}

/// The panel at `now`, from the looper's last reading, drawn into `scene` in place.
pub fn draw(scene: &mut Scene<Press, &'static str>, seen: Seen, now: Time) {
    scene.clear();
    for press in BUTTONS {
        let rect = button(press);
        scene.items.push(Item::Fill {
            rect,
            rgba: 0x2a2a_2aff,
        });
        scene.items.push(Item::Layer {
            at: Point {
                x: rect.x + 8.0,
                y: rect.y + 7.0,
            },
            place: Place(press as usize),
            content: label(press),
        });
        scene.regions.push((rect, press));
    }
    scene.items.push(Item::Layer {
        at: Point { x: 12.0, y: 46.0 },
        place: STATUS,
        content: name(seen.reading.mode),
    });
    let (level, head) = meter(seen).zip(head(seen)).at(now);
    scene.items.push(Item::Fill {
        rect: Rect {
            x: 12.0,
            y: 64.0,
            w: WIDE * level.min(1.0),
            h: 8.0,
        },
        rgba: 0x4caf_50ff,
    });
    scene.items.push(Item::Fill {
        rect: Rect {
            x: 12.0 + WIDE * head,
            y: 76.0,
            w: 2.0,
            h: 8.0,
        },
        rgba: 0xffff_ffff,
    });
}

/// A typesetter that sets each character of a line as a box 6 points wide, 7 apart.
pub struct Boxes;

impl Typeset for Boxes {
    type Content = &'static str;
    type Layer = Vec<Rect>;
    #[allow(clippy::cast_precision_loss)]
    fn typeset(&mut self, line: &'static str) -> Vec<Rect> {
        (0..line.chars().count())
            .map(|n| Rect {
                x: 7.0 * n as f32,
                y: 0.0,
                w: 6.0,
                h: 10.0,
            })
            .collect()
    }
}
