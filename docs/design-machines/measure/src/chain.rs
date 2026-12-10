//! Three audio machines (a gain, a one-pole smoother written as feedback, an echo) composed in the plain form and
//! by combinators, and the same three written by hand as one loop.

use crate::combinators::{Arrow, feedback, lift, mealy};
use std::num::NonZeroUsize;

use clocked::{DelayLine, Machine, Prev, Reset, Tick};

use crate::Audio;

/// The echo's delay: 100 ms at 48 kHz.
pub const DELAY: NonZeroUsize = NonZeroUsize::new(4_800).unwrap();
pub const GAIN: f32 = 0.5;
pub const SMOOTH: f32 = 0.01;
pub const ECHO: f32 = 0.4;

/// The echo's line, silent.
#[must_use]
pub fn line() -> DelayLine<f32> {
    DelayLine::new(DELAY, 0.0)
}

/// A gain, a one-pole smoother written as feedback, and an echo, wired by combinators.
#[must_use]
pub fn wired() -> impl Arrow<Clock = Audio, In = f32, Out = f32> {
    let gain = lift::<Audio, _, _, _>(|x: f32| x * GAIN);
    let smooth = feedback(
        lift::<Audio, _, _, _>(|(x, y): (f32, f32)| {
            let y = y + SMOOTH * (x - y);
            (y, y)
        }),
        0.0,
    );
    let echo = mealy::<Audio, _, _, _, _>(line(), |line: &mut DelayLine<f32>, x: f32| {
        line.feed(|old| {
            let y = x + ECHO * old;
            (y, y)
        })
    });
    gain.then(smooth).then(echo)
}

/// The same three machines as one loop over one struct, written by hand.
pub struct Hand {
    pub smooth: f32,
    pub samples: Box<[f32]>,
    pub at: usize,
}

impl Hand {
    #[must_use]
    pub fn start() -> Self {
        Self {
            smooth: 0.0,
            samples: vec![0.0; DELAY.get()].into_boxed_slice(),
            at: 0,
        }
    }

    pub fn run(&mut self, input: &[f32], output: &mut [f32]) {
        for (x, out) in input.iter().zip(output.iter_mut()) {
            let x = x * GAIN;
            self.smooth += SMOOTH * (x - self.smooth);
            let y = self.smooth + ECHO * self.samples[self.at];
            self.samples[self.at] = y;
            self.at = if self.at + 1 == DELAY.get() {
                0
            } else {
                self.at + 1
            };
            *out = y;
        }
    }

    /// The same loop with the running values held in locals for the block, as an engine programmer writes it.
    pub fn run_in_registers(&mut self, input: &[f32], output: &mut [f32]) {
        let (mut smooth, mut at) = (self.smooth, self.at);
        for (x, out) in input.iter().zip(output.iter_mut()) {
            let x = x * GAIN;
            smooth += SMOOTH * (x - smooth);
            let y = smooth + ECHO * self.samples[at];
            self.samples[at] = y;
            at = if at + 1 == DELAY.get() { 0 } else { at + 1 };
            *out = y;
        }
        (self.smooth, self.at) = (smooth, at);
    }
}

/// A wired machine over a block: one tick per sample.
pub fn run_wired<M: Arrow<In = f32, Out = f32>>(
    machine: &M,
    state: &mut M::State,
    input: &[f32],
    output: &mut [f32],
) {
    for (x, out) in input.iter().zip(output.iter_mut()) {
        *out = machine.step(state, *x);
    }
}

/// The gain, as a plain machine: no state.
pub struct Gain;

impl Machine for Gain {
    type Clock = Audio;
    type In<'t> = f32;
    type Out = f32;
    fn step(&mut self, _: Tick<Audio>, x: f32) -> f32 {
        x * GAIN
    }
}

impl Reset for Gain {
    fn reset(&mut self) {}
}

/// The smoother: its output fed back one tick later.
pub struct Smooth {
    pub y: Prev<f32>,
}

impl Machine for Smooth {
    type Clock = Audio;
    type In<'t> = f32;
    type Out = f32;
    fn step(&mut self, _: Tick<Audio>, x: f32) -> f32 {
        self.y.feed(|y| {
            let y = y + SMOOTH * (x - y);
            (y, y)
        })
    }
}

impl Reset for Smooth {
    fn reset(&mut self) {
        self.y.reset();
    }
}

/// The echo: a delay line fed back into itself.
pub struct Echo {
    pub line: DelayLine<f32>,
}

impl Machine for Echo {
    type Clock = Audio;
    type In<'t> = f32;
    type Out = f32;
    fn step(&mut self, _: Tick<Audio>, x: f32) -> f32 {
        self.line.feed(|old| {
            let y = x + ECHO * old;
            (y, y)
        })
    }
}

impl Reset for Echo {
    fn reset(&mut self) {
        self.line.reset();
    }
}

/// The three one after the other, as an application author writes them: a struct of the parts, and a step that
/// calls each.
pub struct Chain {
    pub gain: Gain,
    pub smooth: Smooth,
    pub echo: Echo,
}

impl Chain {
    #[must_use]
    pub fn new() -> Self {
        Self {
            gain: Gain,
            smooth: Smooth { y: Prev::new(0.0) },
            echo: Echo { line: line() },
        }
    }
}

impl Default for Chain {
    fn default() -> Self {
        Self::new()
    }
}

impl Reset for Chain {
    fn reset(&mut self) {
        self.gain.reset();
        self.smooth.reset();
        self.echo.reset();
    }
}

impl Machine for Chain {
    type Clock = Audio;
    type In<'t> = f32;
    type Out = f32;
    fn step(&mut self, tick: Tick<Audio>, x: f32) -> f32 {
        let x = self.gain.step(tick, x);
        let x = self.smooth.step(tick, x);
        self.echo.step(tick, x)
    }
}

/// A test tone: a sum of two sines and a click, the same on every run.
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
