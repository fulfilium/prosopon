//! The looper's core on the clocked crate: a take that records, stops, overdubs and plays, a gain that slews, and a
//! meter, on the audio clock; a panel on the frame clock that draws a scene, sends the presses its buttons answer
//! through a queue and reads the looper's reading through a latest; and a typesetter on a clock of its own for the
//! panel's labels. No sound card and no window: the tests drive the clocks, and `main` times a step and a frame.

use std::hint::black_box;
use std::num::NonZeroUsize;
use std::time::Instant;

use clocked::{
    Clock, Full, Latest, Machine, Periodic, Prev, Queue, Read, Readout, Reset, Runner, Tick, Write,
};
use scene::{Canvas, Memo, Point, Scene, Time, Typesetter};

use panel::{BUTTONS, Boxes, PLACES, Seen, Typing};

mod panel;
#[cfg(test)]
mod tests;

#[global_allocator]
static COUNTING: clocked::laws::Counting = clocked::laws::Counting;

/// The sound card's clock.
pub struct Audio;
impl Clock for Audio {}
impl Periodic for Audio {
    const RATE: u32 = 48_000;
}

/// The display's clock: a tick at each frame the screen asks for, at no fixed rate.
pub struct Frame;
impl Clock for Frame {}

/// Four seconds at 48 kHz: the longest take.
pub const TAPE: usize = 4 * 48_000;
const SLEW: f32 = 0.001;
const DECAY: f32 = 0.9995;

/// A press of the panel, parsed once on the frame's side; it crosses to the sound card in a queue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Record,
    Stop,
    Overdub,
    Play,
}

/// What reaches the looper at one tick: the microphone, and a press or a gain on the few ticks that have one.
#[derive(Clone, Copy, Debug, PartialEq)]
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

/// One loop: where it is, and its samples, taken once at start in a boxed slice.
#[derive(Clone)]
pub struct Take {
    pub mode: Mode,
    tape: Box<[f32]>,
}

impl Take {
    #[must_use]
    pub fn empty() -> Self {
        Self {
            mode: Mode::Empty,
            tape: vec![0.0; TAPE].into_boxed_slice(),
        }
    }
}

/// A press decides first, then the take sounds, with the microphone heard through.
impl Machine for Take {
    type Clock = Audio;
    type In<'t> = (f32, Option<Press>);
    type Out = f32;
    fn step(&mut self, _: Tick<Audio>, (mic, press): (f32, Option<Press>)) -> f32 {
        if let Some(press) = press {
            self.mode = self.mode.decide(press);
        }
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

/// The take empties; its tape stays, since nothing reads a sample before it is recorded again.
impl Reset for Take {
    fn reset(&mut self) {
        self.mode = Mode::Empty;
    }
}

/// A gain that slews to its target, so a change does not click: a one-pole smoother, fed back through a delay.
pub struct Ramp {
    now: Prev<f32>,
    to: f32,
}

impl Ramp {
    #[must_use]
    pub const fn unity() -> Self {
        Self {
            now: Prev::new(1.0),
            to: 1.0,
        }
    }
}

/// The smoother's step: from the last gain toward `to`.
#[must_use]
pub fn slew(now: f32, to: f32) -> f32 {
    now + SLEW * (to - now)
}

impl Machine for Ramp {
    type Clock = Audio;
    type In<'t> = (f32, Option<f32>);
    type Out = f32;
    fn step(&mut self, _: Tick<Audio>, (x, to): (f32, Option<f32>)) -> f32 {
        if let Some(to) = to {
            self.to = to;
        }
        self.now.feed(|now| {
            let now = slew(now, self.to);
            (x * now, now)
        })
    }
}

impl Reset for Ramp {
    fn reset(&mut self) {
        *self = Self::unity();
    }
}

/// A peak meter: it hears a sample and passes it on; its level, the loudest recent sample falling away, is a reading.
#[derive(Default)]
pub struct Meter {
    peak: f32,
}

impl Machine for Meter {
    type Clock = Audio;
    type In<'t> = f32;
    type Out = f32;
    fn step(&mut self, _: Tick<Audio>, x: f32) -> f32 {
        self.peak = x.abs().max(self.peak * DECAY);
        x
    }
}

impl Readout for Meter {
    type Reading = f32;
    fn reading(&self) -> f32 {
        self.peak
    }
}

impl Reset for Meter {
    fn reset(&mut self) {
        self.peak = 0.0;
    }
}

/// What the looper shows: read by the panel on its own clock, through a buffer that keeps the latest.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reading {
    pub mode: Mode,
    pub level: f32,
}

impl Reading {
    pub const REST: Reading = Reading {
        mode: Mode::Empty,
        level: 0.0,
    };
}

/// One loop, its gain and its meter.
pub struct Looper {
    take: Take,
    gain: Ramp,
    meter: Meter,
}

impl Looper {
    #[must_use]
    pub fn new() -> Self {
        Self {
            take: Take::empty(),
            gain: Ramp::unity(),
            meter: Meter::default(),
        }
    }
}

impl Default for Looper {
    fn default() -> Self {
        Self::new()
    }
}

/// A sample out at each tick; what the panel shows is a reading, taken once a block.
impl Machine for Looper {
    type Clock = Audio;
    type In<'t> = Heard;
    type Out = f32;
    fn step(&mut self, t: Tick<Audio>, heard: Heard) -> f32 {
        let played = self.take.step(t, (heard.mic, heard.press));
        let out = self.gain.step(t, (played, heard.gain));
        self.meter.step(t, out)
    }
}

impl Readout for Looper {
    type Reading = Reading;
    fn reading(&self) -> Reading {
        Reading {
            mode: self.take.mode,
            level: self.meter.reading(),
        }
    }
}

impl Reset for Looper {
    fn reset(&mut self) {
        self.take.reset();
        self.gain.reset();
        self.meter.reset();
    }
}

clocked::product! {
    pub struct Loops, LoopsIn, LoopsOut on Audio { kick: Take, bass: Take, voice: Take }
}

/// What reaches the band at one tick: the microphone, a press for any of its loops, and a gain.
#[derive(Clone, Copy, Debug)]
pub struct Cue {
    pub mic: f32,
    pub kick: Option<Press>,
    pub bass: Option<Press>,
    pub voice: Option<Press>,
    pub gain: Option<f32>,
}

/// A bank of three named loops, mixed, through one gain and one meter.
pub struct Band {
    loops: Loops,
    gain: Ramp,
    meter: Meter,
}

impl Band {
    #[must_use]
    pub fn new() -> Self {
        Self {
            loops: Loops {
                kick: Take::empty(),
                bass: Take::empty(),
                voice: Take::empty(),
            },
            gain: Ramp::unity(),
            meter: Meter::default(),
        }
    }
}

impl Default for Band {
    fn default() -> Self {
        Self::new()
    }
}

impl Machine for Band {
    type Clock = Audio;
    type In<'t> = Cue;
    type Out = f32;
    fn step(&mut self, t: Tick<Audio>, cue: Cue) -> f32 {
        let LoopsOut { kick, bass, voice } = self.loops.step(
            t,
            LoopsIn {
                kick: (cue.mic, cue.kick),
                bass: (cue.mic, cue.bass),
                voice: (cue.mic, cue.voice),
            },
        );
        let out = self.gain.step(t, (kick + bass + voice, cue.gain));
        self.meter.step(t, out)
    }
}

impl Readout for Band {
    type Reading = f32;
    fn reading(&self) -> f32 {
        self.meter.reading()
    }
}

impl Reset for Band {
    fn reset(&mut self) {
        self.loops.reset();
        self.gain.reset();
        self.meter.reset();
    }
}

/// The audio clock's root: the looper, the queue's reading end its presses come through, and the latest its reading
/// goes out through, with the time it was read.
pub struct Sound {
    pub looper: Looper,
    presses: Read<Audio, Queue<Press, 64>>,
    shown: Write<Audio, Latest<Seen>>,
}

impl Sound {
    /// What the looper hears at `t`: the microphone, and the next press waiting in the queue. This is the crossing a
    /// replay records.
    pub fn hear(&mut self, t: Tick<Audio>, mic: f32) -> Heard {
        Heard {
            mic,
            press: self.presses.pop(t),
            gain: None,
        }
    }
}

impl Machine for Sound {
    type Clock = Audio;
    type In<'t> = f32;
    type Out = f32;
    fn step(&mut self, t: Tick<Audio>, mic: f32) -> f32 {
        let heard = self.hear(t, mic);
        self.looper.step(t, heard)
    }

    /// The block's ticks, then the looper's reading out once, at its last tick.
    fn run<'t>(&mut self, ticks: clocked::Ticks<Audio>, input: &[f32], output: &mut [f32])
    where
        Self::In<'t>: Copy,
    {
        let mut last = None;
        for (t, &mic, out) in ticks.each(input, output) {
            *out = self.step(t, mic);
            last = Some(t);
        }
        if let Some(t) = last {
            let seen = Seen {
                at: Time::of(t),
                reading: self.looper.reading(),
            };
            self.shown.put(t, seen);
        }
    }
}

/// What the panel did with a frame's press.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sent {
    Nothing,
    Queued,
    Refused(Press),
}

/// What a frame draws: the looper's latest reading, and what became of the frame's press.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drawn {
    pub reading: Reading,
    pub sent: Sent,
}

/// What the host gives a frame: the display's time for it, and where the pointer went down, if it did.
#[derive(Clone, Copy, Debug)]
pub struct Look {
    pub now: Time,
    pub pointer: Option<Point>,
}

/// The panel's typeset layers: a slot for each place's last label and one for its next, and a few more for labels
/// shown before.
pub type Labels = Memo<Frame, Boxes, 8, 16, PLACES>;

/// The frame clock's root: the queue's writing end presses go through, the latest the looper's reading comes from,
/// the scene it drew last, and its labels.
pub struct Panel {
    presses: Write<Frame, Queue<Press, 64>>,
    shown: Read<Frame, Latest<Seen>>,
    scene: Scene<Press, &'static str>,
    labels: Labels,
}

/// A press lands on the scene the frame before drew, which is what the pointer pressed; then the panel draws anew.
impl Machine for Panel {
    type Clock = Frame;
    type In<'t> = Look;
    type Out = Drawn;
    fn step(&mut self, t: Tick<Frame>, look: Look) -> Drawn {
        let press = look.pointer.and_then(|at| self.scene.hit(at));
        let sent = match press.map(|press| self.presses.push(t, press)) {
            None => Sent::Nothing,
            Some(Ok(())) => Sent::Queued,
            Some(Err(Full(press))) => Sent::Refused(press),
        };
        let seen = self.shown.read(t);
        panel::draw(&mut self.scene, seen, look.now);
        self.labels.frame(t, &self.scene);
        Drawn {
            reading: seen.reading,
            sent,
        }
    }
}

impl Panel {
    /// The scene the last frame drew.
    #[must_use]
    pub fn scene(&self) -> &Scene<Press, &'static str> {
        &self.scene
    }

    /// Paints the last frame onto `canvas`.
    pub fn paint(&self, canvas: &mut impl Canvas<Vec<scene::Rect>>) {
        self.scene.paint(&self.labels, canvas);
    }
}

/// The three roots, joined by their buffers: the sound card's, the panel's, and the typesetter's.
#[must_use]
pub fn wired() -> (Sound, Panel, Typesetter<Typing, Boxes, 8>) {
    let (press_in, press_out) = clocked::queue();
    let (shown_in, shown_out) = clocked::latest(Seen::REST);
    let (typesetter, labels) = scene::typesetting(Boxes);
    (
        Sound {
            looper: Looper::new(),
            presses: press_out,
            shown: shown_in,
        },
        Panel {
            presses: press_in,
            shown: shown_out,
            scene: Scene::with_capacity(16, BUTTONS.len()),
            labels,
        },
        typesetter,
    )
}

/// A test tone: two sines and a click every quarter second, the same on every run.
#[must_use]
pub fn tone(len: usize) -> Vec<f32> {
    #[allow(clippy::cast_precision_loss)]
    (0..len)
        .map(|n| {
            let t = n as f32 / 48_000.0;
            (t * 440.0 * std::f32::consts::TAU).sin()
                + 0.3 * (t * 97.0 * std::f32::consts::TAU).sin()
                + f32::from(u8::from(n % 12_000 == 0))
        })
        .collect()
}

/// The presses a session makes in turn, one every tenth of a second.
pub const SCRIPT: [Press; 6] = [
    Press::Record,
    Press::Play,
    Press::Overdub,
    Press::Play,
    Press::Stop,
    Press::Play,
];

/// A session at the looper, the same on every run: the tone, the script's presses, and a gain now and then.
#[must_use]
pub fn session(len: usize) -> Vec<Heard> {
    tone(len)
        .into_iter()
        .enumerate()
        .map(|(n, mic)| Heard {
            mic,
            press: (n % 4_800 == 0).then(|| SCRIPT[n / 4_800 % SCRIPT.len()]),
            gain: (n % 7_000 == 0).then_some(if n % 14_000 == 0 { 0.5 } else { 1.0 }),
        })
        .collect()
}

/// The session at the band, with the loops pressed in turn.
#[must_use]
pub fn cues(len: usize) -> Vec<Cue> {
    session(len)
        .into_iter()
        .enumerate()
        .map(|(n, heard)| {
            let turn = n / 4_800 % 3;
            Cue {
                mic: heard.mic,
                kick: heard.press.filter(|_| turn == 0),
                bass: heard.press.filter(|_| turn == 1),
                voice: heard.press.filter(|_| turn == 2),
                gain: heard.gain,
            }
        })
        .collect()
}

/// The sound card's block.
pub const BLOCK: NonZeroUsize = NonZeroUsize::new(256).unwrap();

const SECOND: usize = 48_000;
const SECONDS: u32 = 100;
const ROUNDS: usize = 15;

/// The median over rounds of `seconds`' time, in nanoseconds a sample.
fn timed(mut second: impl FnMut()) -> f64 {
    let mut rounds: Vec<f64> = (0..ROUNDS)
        .map(|_| {
            let start = Instant::now();
            for _ in 0..SECONDS {
                second();
            }
            #[allow(clippy::cast_precision_loss)]
            let samples = f64::from(SECONDS) * SECOND as f64;
            start.elapsed().as_secs_f64() * 1e9 / samples
        })
        .collect();
    rounds.sort_by(f64::total_cmp);
    rounds[ROUNDS / 2]
}

/// One second of `machine` in the sound card's blocks, a reading after each.
fn second<M: Machine<Clock = Audio, Out = f32> + Readout>(
    audio: &mut Runner<Audio>,
    machine: &mut M,
    input: &[M::In<'_>],
    output: &mut [f32],
) where
    for<'t> M::In<'t>: Copy,
{
    for (x, o) in input
        .chunks(BLOCK.get())
        .zip(output.chunks_mut(BLOCK.get()))
    {
        audio.run(machine, black_box(x), black_box(o));
        black_box(machine.reading());
    }
}

/// A canvas that only sums what it would cover, so that a timed frame paints without a window.
struct Ink(f32);

impl Canvas<Vec<scene::Rect>> for Ink {
    fn fill(&mut self, rect: scene::Rect, _: u32) {
        self.0 += rect.w * rect.h;
    }
    fn layer(&mut self, _: Point, layer: &Vec<scene::Rect>) {
        self.0 += layer.iter().map(|rect| rect.w * rect.h).sum::<f32>();
    }
}

/// The median over rounds of a panel frame's time: the scene drawn, one hit test that lands on no button, the labels
/// from the memo, and the paint, in nanoseconds a frame.
fn frame_ns() -> f64 {
    const FRAMES: u32 = 100_000;
    let (_, mut panel, mut typesetter) = wired();
    let (mut frames, mut typing) = (Runner::new(Frame), Runner::new(Typing));
    let look = Look {
        now: Time::ZERO,
        pointer: Some(Point { x: 0.0, y: 0.0 }),
    };
    for _ in 0..4 * PLACES {
        frames.step(&mut panel, look);
        typing.step(&mut typesetter, ());
    }
    let mut ink = Ink(0.0);
    let mut rounds: Vec<f64> = (0..ROUNDS)
        .map(|_| {
            let start = Instant::now();
            for _ in 0..FRAMES {
                black_box(frames.step(&mut panel, black_box(look)));
                panel.paint(&mut ink);
            }
            start.elapsed().as_secs_f64() * 1e9 / f64::from(FRAMES)
        })
        .collect();
    black_box(ink.0);
    rounds.sort_by(f64::total_cmp);
    rounds[ROUNDS / 2]
}

fn main() {
    let mut audio = Runner::new(Audio);
    let mut output = vec![0.0; SECOND];

    let heard = session(SECOND);
    let mut looper = Box::new(Looper::new());
    let looper_ns = timed(|| second(&mut audio, &mut *looper, &heard, &mut output));

    let cues = cues(SECOND);
    let mut band = Box::new(Band::new());
    let band_ns = timed(|| second(&mut audio, &mut *band, &cues, &mut output));

    println!(
        "the looper's core, a reading a block of {}: {looper_ns:.2} ns a sample (the note's figure: 6.37)",
        BLOCK.get()
    );
    println!(
        "a band of three loops by product!: {band_ns:.2} ns a sample (the note's figure: 8.63)"
    );
    println!(
        "one panel frame, drawn, hit-tested and painted: {:.0} ns (the note's figure: 145)",
        frame_ns()
    );
}
