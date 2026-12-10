//! The looper's core, which every candidate page shares: what a press decides, what a take sounds, a gain that
//! slews, a meter, and the painted control page. The pages in `pages` differ only in where state lives and how
//! the parts are wired.

/// Four seconds at 48 kHz: the longest take.
pub const TAPE: usize = 4 * 48_000;
const SLEW: f32 = 0.001;
const DECAY: f32 = 0.9995;

/// A press of the control page, parsed once on the page's side; it crosses to the sound card in a queue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Record,
    Stop,
    Overdub,
    Play,
}

/// What reaches the looper at one tick of the sound card. A press or a gain arrives on few ticks; the queue between
/// the clocks is drained at the first tick of a block.
#[derive(Clone, Copy, Debug)]
pub struct Heard {
    pub mic: f32,
    pub press: Option<Press>,
    pub gain: Option<f32>,
}

/// Where a take is. `len` and `at` are below [`TAPE`]; a take that fills the tape plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Empty,
    Recording { len: usize },
    Stopped { len: usize },
    Playing { len: usize, at: usize },
    Overdubbing { len: usize, at: usize },
}

impl Mode {
    /// What a press decides. A press that means nothing where the take is leaves it there.
    #[must_use]
    pub fn decide(self, press: Press) -> Mode {
        use Mode::{Empty, Overdubbing, Playing, Recording, Stopped};
        match (self, press) {
            (
                Empty | Recording { .. } | Stopped { .. } | Playing { .. } | Overdubbing { .. },
                Press::Record,
            ) => Recording { len: 0 },
            (Empty | Recording { len: 0 }, Press::Stop | Press::Play | Press::Overdub) => Empty,
            (Recording { len } | Stopped { len }, Press::Play) => Playing { len, at: 0 },
            (Recording { len } | Stopped { len }, Press::Overdub) => Overdubbing { len, at: 0 },
            (
                Recording { len } | Stopped { len } | Playing { len, .. } | Overdubbing { len, .. },
                Press::Stop,
            ) => Stopped { len },
            (Playing { len, at } | Overdubbing { len, at }, Press::Overdub) => {
                Overdubbing { len, at }
            }
            (Playing { len, at } | Overdubbing { len, at }, Press::Play) => Playing { len, at },
        }
    }
}

/// The running state of a take: where it is, and its samples, taken once at start.
#[derive(Clone)]
pub struct Take {
    pub mode: Mode,
    pub tape: Box<[f32]>,
}

impl Take {
    #[must_use]
    pub fn empty() -> Self {
        Self {
            mode: Mode::Empty,
            tape: vec![0.0; TAPE].into_boxed_slice(),
        }
    }

    /// One tick: a press decides first, then the take sounds.
    pub fn hear(&mut self, mic: f32, press: Option<Press>) -> f32 {
        if let Some(press) = press {
            self.mode = self.mode.decide(press);
        }
        self.sound(mic)
    }

    /// One tick: what the take sounds, with the microphone heard through.
    fn sound(&mut self, mic: f32) -> f32 {
        let next = |at: usize, len: usize| if at + 1 == len { 0 } else { at + 1 };
        match self.mode {
            Mode::Empty | Mode::Stopped { .. } => mic,
            Mode::Recording { len } => {
                self.tape[len] = mic;
                self.mode = if len + 1 == TAPE {
                    Mode::Playing { len: TAPE, at: 0 }
                } else {
                    Mode::Recording { len: len + 1 }
                };
                mic
            }
            Mode::Playing { len, at } => {
                self.mode = Mode::Playing {
                    len,
                    at: next(at, len),
                };
                mic + self.tape[at]
            }
            Mode::Overdubbing { len, at } => {
                let played = self.tape[at];
                self.tape[at] = played + mic;
                self.mode = Mode::Overdubbing {
                    len,
                    at: next(at, len),
                };
                mic + played
            }
        }
    }
}

/// A gain that slews to its target, so a change does not click.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ramp {
    pub now: f32,
    pub to: f32,
}

impl Ramp {
    pub const UNITY: Ramp = Ramp { now: 1.0, to: 1.0 };

    pub fn apply(&mut self, x: f32, to: Option<f32>) -> f32 {
        if let Some(to) = to {
            self.to = to;
        }
        self.now += SLEW * (self.to - self.now);
        x * self.now
    }
}

/// A peak meter: the loudest recent sample, falling away.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Meter {
    pub peak: f32,
}

impl Meter {
    pub fn level(&mut self, x: f32) -> f32 {
        self.peak = x.abs().max(self.peak * DECAY);
        self.peak
    }
}

/// What the looper shows: read by the painter on its own clock, through a buffer that keeps the last.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reading {
    pub mode: Mode,
    pub level: f32,
}

/// One tick of the wired and held candidates: the sample they sound and what they show, made at every tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Played {
    pub out: f32,
    pub reading: Reading,
}

/// A rectangle on the page, in points from its top left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    #[must_use]
    pub fn holds(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
}

/// What a producer draws: placed shapes and text, and the regions a press lands in, each carrying its message.
#[derive(Clone, Debug)]
pub enum Item {
    Fill { rect: Rect, rgba: u32 },
    Text { at: (f32, f32), words: &'static str },
}

#[derive(Clone, Debug)]
pub struct Scene<M> {
    pub items: Vec<Item>,
    pub regions: Vec<(Rect, M)>,
}

impl<M> Default for Scene<M> {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            regions: Vec::new(),
        }
    }
}

impl<M: Copy> Scene<M> {
    /// The message of the region a press at `(x, y)` lands in: the last drawn, which is on top.
    #[must_use]
    pub fn hit(&self, x: f32, y: f32) -> Option<M> {
        self.regions
            .iter()
            .rev()
            .find(|(rect, _)| rect.holds(x, y))
            .map(|&(_, m)| m)
    }
}

/// The painter's own state: the meter's shown height, which falls smoothly between frames.
#[derive(Clone, Copy, Debug, Default)]
pub struct Shown {
    pub level: f32,
}

/// The painter at one frame: the reading in, the scene out, drawn into buffers that keep their size.
pub fn paint(shown: &mut Shown, reading: Reading, scene: &mut Scene<Press>) {
    shown.level = reading.level.max(shown.level * 0.9);
    scene.items.clear();
    scene.regions.clear();
    let buttons = [
        ("record", Press::Record),
        ("stop", Press::Stop),
        ("overdub", Press::Overdub),
        ("play", Press::Play),
    ];
    #[allow(clippy::cast_precision_loss)]
    for (n, (words, press)) in buttons.into_iter().enumerate() {
        let rect = Rect {
            x: 12.0 + 76.0 * n as f32,
            y: 12.0,
            w: 70.0,
            h: 24.0,
        };
        scene.items.push(Item::Fill {
            rect,
            rgba: 0x2a2a_2aff,
        });
        scene.items.push(Item::Text {
            at: (rect.x + 8.0, rect.y + 16.0),
            words,
        });
        scene.regions.push((rect, press));
    }
    let words = match reading.mode {
        Mode::Empty => "empty",
        Mode::Recording { .. } => "recording",
        Mode::Stopped { .. } => "stopped",
        Mode::Playing { .. } => "playing",
        Mode::Overdubbing { .. } => "overdubbing",
    };
    scene.items.push(Item::Text {
        at: (12.0, 56.0),
        words,
    });
    scene.items.push(Item::Fill {
        rect: Rect {
            x: 12.0,
            y: 64.0,
            w: 300.0 * shown.level.min(1.0),
            h: 8.0,
        },
        rgba: 0x4caf_50ff,
    });
}

impl crate::Machine for Take {
    type Clock = crate::Audio;
    type In = (f32, Option<Press>);
    type Out = f32;
    fn step(&mut self, _: crate::Tick<crate::Audio>, (mic, press): Self::In) -> f32 {
        self.hear(mic, press)
    }
}

impl crate::Machine for Ramp {
    type Clock = crate::Audio;
    type In = (f32, Option<f32>);
    type Out = f32;
    fn step(&mut self, _: crate::Tick<crate::Audio>, (x, to): Self::In) -> f32 {
        self.apply(x, to)
    }
}

/// The meter hears a sample and passes it on; its level is a reading.
impl crate::Machine for Meter {
    type Clock = crate::Audio;
    type In = f32;
    type Out = f32;
    fn step(&mut self, _: crate::Tick<crate::Audio>, x: f32) -> f32 {
        self.level(x);
        x
    }
}

impl crate::Readout for Meter {
    type Reading = f32;
    fn reading(&self) -> f32 {
        self.peak
    }
}

/// The take empties; its tape stays, since nothing reads a sample before it is recorded again.
impl crate::Reset for Take {
    fn reset(&mut self) {
        self.mode = Mode::Empty;
    }
}

impl crate::Reset for Ramp {
    fn reset(&mut self) {
        *self = Ramp::UNITY;
    }
}

impl crate::Reset for Meter {
    fn reset(&mut self) {
        self.peak = 0.0;
    }
}
