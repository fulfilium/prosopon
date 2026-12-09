//! Three audio machines (a gain, a one-pole smoother written as feedback, an echo) composed in the plain form and
//! by combinators, and the same three written by hand as one loop.

use crate::combinators::{Arrow, feedback, lift, mealy};
use crate::{Audio, Machine, Prev, Tick};

/// The echo's delay: 100 ms at 48 kHz.
pub const DELAY: usize = 4_800;
pub const GAIN: f32 = 0.5;
pub const SMOOTH: f32 = 0.01;
pub const ECHO: f32 = 0.4;

/// A delay line and the place in it.
#[derive(Clone)]
pub struct Ring {
    pub samples: [f32; DELAY],
    pub at: usize,
}

impl Ring {
    /// The ring is part of the machine's one block of state, so it is an array, not a boxed slice; at 19 KB it is
    /// built once at start on a stack that holds it.
    #[must_use]
    #[expect(clippy::large_stack_arrays)]
    pub const fn silent() -> Self {
        Self {
            samples: [0.0; DELAY],
            at: 0,
        }
    }
}

/// A gain, a one-pole smoother written as feedback, and an echo, wired by combinators.
#[must_use]
pub fn wired() -> impl Arrow<Clock = Audio, In = f32, Out = f32> {
    let gain = lift::<Audio, _, _, _>(|x: f32| x * GAIN);
    let smooth = feedback(
        lift::<Audio, _, _, _>(|(x, y): (f32, Prev<f32>)| {
            let y = y.get() + SMOOTH * (x - y.get());
            (y, y)
        }),
        0.0,
    );
    let echo = mealy::<Audio, _, _, _, _>(Ring::silent(), |ring: &mut Ring, x: f32| {
        let out = x + ECHO * ring.samples[ring.at];
        ring.samples[ring.at] = out;
        ring.at = if ring.at + 1 == DELAY { 0 } else { ring.at + 1 };
        out
    });
    gain.then(smooth).then(echo)
}

/// The same three machines as one loop over one struct, written by hand.
pub struct Hand {
    pub smooth: f32,
    pub ring: Ring,
}

impl Hand {
    #[must_use]
    pub const fn start() -> Self {
        Self {
            smooth: 0.0,
            ring: Ring::silent(),
        }
    }

    pub fn run(&mut self, input: &[f32], output: &mut [f32]) {
        for (x, out) in input.iter().zip(output.iter_mut()) {
            let x = x * GAIN;
            self.smooth += SMOOTH * (x - self.smooth);
            let y = self.smooth + ECHO * self.ring.samples[self.ring.at];
            self.ring.samples[self.ring.at] = y;
            self.ring.at = if self.ring.at + 1 == DELAY {
                0
            } else {
                self.ring.at + 1
            };
            *out = y;
        }
    }

    /// The same loop with the running values held in locals for the block, as an engine programmer writes it.
    pub fn run_in_registers(&mut self, input: &[f32], output: &mut [f32]) {
        let (mut smooth, mut at) = (self.smooth, self.ring.at);
        for (x, out) in input.iter().zip(output.iter_mut()) {
            let x = x * GAIN;
            smooth += SMOOTH * (x - smooth);
            let y = smooth + ECHO * self.ring.samples[at];
            self.ring.samples[at] = y;
            at = if at + 1 == DELAY { 0 } else { at + 1 };
            *out = y;
        }
        (self.smooth, self.ring.at) = (smooth, at);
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
    type In = f32;
    type Out = f32;
    fn step(&mut self, _: Tick<Audio>, x: f32) -> f32 {
        x * GAIN
    }
}

/// The smoother: its output fed back one tick later.
pub struct Smooth {
    pub y: Prev<f32>,
}

impl Machine for Smooth {
    type Clock = Audio;
    type In = f32;
    type Out = f32;
    fn step(&mut self, _: Tick<Audio>, x: f32) -> f32 {
        let y = self.y.get() + SMOOTH * (x - self.y.get());
        self.y.set(y);
        y
    }
}

/// The echo: a delay line fed back into itself.
pub struct Echo {
    pub ring: Ring,
}

impl Machine for Echo {
    type Clock = Audio;
    type In = f32;
    type Out = f32;
    fn step(&mut self, _: Tick<Audio>, x: f32) -> f32 {
        let ring = &mut self.ring;
        let out = x + ECHO * ring.samples[ring.at];
        ring.samples[ring.at] = out;
        ring.at = if ring.at + 1 == DELAY { 0 } else { ring.at + 1 };
        out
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
    pub const fn new() -> Self {
        Self {
            gain: Gain,
            smooth: Smooth { y: Prev::new(0.0) },
            echo: Echo {
                ring: Ring::silent(),
            },
        }
    }
}

impl Default for Chain {
    fn default() -> Self {
        Self::new()
    }
}

impl Machine for Chain {
    type Clock = Audio;
    type In = f32;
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
