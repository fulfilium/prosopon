//! The least of `docs/design-machines.md` that the measurements need: clocks, the ticks only a runner makes, the
//! machine trait, a runner over blocks, and the candidates the note compares.

use std::marker::PhantomData;
use std::num::NonZeroUsize;

pub mod chain;
pub mod combinators;
pub mod laws;
pub mod looper;
pub mod pages;
pub mod records;

/// A domain of ticks. Two clocks at the same rate are still two clocks: two sound cards at 48 kHz drift.
pub trait Clock: 'static {}

/// A clock whose tick `n` falls at `n / RATE` seconds.
pub trait Periodic: Clock {
    const RATE: u32;
}

/// The sound card's clock.
pub struct Audio;
impl Clock for Audio {}
impl Periodic for Audio {
    const RATE: u32 = 48_000;
}

/// The display's clock: a tick at each frame the screen asks for, at no fixed rate.
pub struct Frame;
impl Clock for Frame {}

/// The `n`th tick of `C`. Only a runner of `C` makes one, so only a machine on `C` can be stepped with it.
pub struct Tick<C> {
    n: u64,
    clock: PhantomData<fn() -> C>,
}

impl<C> Clone for Tick<C> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<C> Copy for Tick<C> {}

impl<C> Tick<C> {
    #[must_use]
    pub fn n(self) -> u64 {
        self.n
    }
}

/// The ticks of one block. Only a runner makes one, so a machine that holds a tick cannot make the ticks after it.
pub struct Ticks<C> {
    first: u64,
    len: usize,
    clock: PhantomData<fn() -> C>,
}

impl<C> Ticks<C> {
    /// Each tick of the block with its input and the place for its output; as many as the block has ticks.
    pub fn each<'a, I, O>(
        self,
        input: &'a [I],
        output: &'a mut [O],
    ) -> impl Iterator<Item = (Tick<C>, &'a I, &'a mut O)> {
        let (first, len) = (self.first, self.len.min(input.len()).min(output.len()));
        input[..len]
            .iter()
            .zip(&mut output[..len])
            .enumerate()
            .map(move |(at, (x, out))| {
                let tick = Tick {
                    n: first + at as u64,
                    clock: PhantomData,
                };
                (tick, x, out)
            })
    }
}

/// A causal function from a stream of `In` to a stream of `Out`, one of each per tick of `Clock`. `&mut self` is
/// the state it threads from one tick to the next.
pub trait Machine {
    type Clock: Clock;
    type In;
    type Out;
    fn step(&mut self, tick: Tick<Self::Clock>, input: Self::In) -> Self::Out;

    /// One tick for each input. A machine may override this to hold its scalars in locals for the block.
    fn run(&mut self, ticks: Ticks<Self::Clock>, input: &[Self::In], output: &mut [Self::Out])
    where
        Self::In: Copy,
    {
        for (tick, x, out) in ticks.each(input, output) {
            *out = self.step(tick, *x);
        }
    }
}

/// What a machine shows between its steps: a reading of its state alone, which takes no input and steps nothing,
/// so a runner reads it once a block, as often as another clock samples it.
pub trait Readout: Machine {
    type Reading;
    fn reading(&self) -> Self::Reading;
}

/// Running state back to rest, in place: configuration and storage stay, nothing is allocated. Clearing a take,
/// recycling a pool's slot, replaying from the start and leaving a page are each a reset.
pub trait Reset {
    fn reset(&mut self);
}

/// Pipe: `a`'s output is `b`'s input at the same tick, and the state is the pair.
pub struct Pipe<A, B>(pub A, pub B);

impl<A: Machine, B: Machine<Clock = A::Clock, In = A::Out>> Machine for Pipe<A, B> {
    type Clock = A::Clock;
    type In = A::In;
    type Out = B::Out;
    fn step(&mut self, tick: Tick<Self::Clock>, input: A::In) -> B::Out {
        self.1.step(tick, self.0.step(tick, input))
    }
}

impl<A: Reset, B: Reset> Reset for Pipe<A, B> {
    fn reset(&mut self) {
        self.0.reset();
        self.1.reset();
    }
}

/// Product: a pair of machines on one clock is a machine of pairs, each part stepped on its own input.
impl<A: Machine, B: Machine<Clock = A::Clock>> Machine for (A, B) {
    type Clock = A::Clock;
    type In = (A::In, B::In);
    type Out = (A::Out, B::Out);
    fn step(&mut self, tick: Tick<Self::Clock>, (a, b): Self::In) -> Self::Out {
        (self.0.step(tick, a), self.1.step(tick, b))
    }
}

impl<A: Reset, B: Reset> Reset for (A, B) {
    fn reset(&mut self) {
        self.0.reset();
        self.1.reset();
    }
}

/// Product of `N`: an array of machines is a machine of arrays, the parts stepped in index order.
impl<M: Machine, const N: usize> Machine for [M; N] {
    type Clock = M::Clock;
    type In = [M::In; N];
    type Out = [M::Out; N];
    fn step(&mut self, tick: Tick<Self::Clock>, input: Self::In) -> Self::Out {
        let mut at = 0;
        input.map(|x| {
            let out = self[at].step(tick, x);
            at += 1;
            out
        })
    }
}

impl<M: Reset, const N: usize> Reset for [M; N] {
    fn reset(&mut self) {
        self.iter_mut().for_each(Reset::reset);
    }
}

/// A value carried from one tick to the next: the delay that makes a feedback loop well defined. `feed` is the
/// only access, so the value of the previous tick is read before the next is written, and the next is always
/// written.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Prev<T>(T);

impl<T: Copy> Prev<T> {
    #[must_use]
    pub const fn new(first: T) -> Self {
        Self(first)
    }

    /// One tick of feedback, `(o, zₙ) = f(zₙ₋₁)`: `f` is handed the previous tick's value and answers this
    /// tick's output and the value for the next. Several siblings read one delay by stepping inside `f`.
    pub fn feed<O>(&mut self, f: impl FnOnce(T) -> (O, T)) -> O {
        let (out, next) = f(self.0);
        self.0 = next;
        out
    }
}

/// A delay of `len` ticks: `Prev` over a run of samples. Its samples are taken once, at start, in a boxed slice, so
/// a store into them cannot be a store into the fields of the machine that holds it, and the compiler keeps those
/// fields in registers across a block.
#[derive(Clone)]
pub struct DelayLine {
    samples: Box<[f32]>,
    /// Below `samples.len()`.
    at: usize,
}

impl DelayLine {
    /// Silent, `len` ticks long.
    #[must_use]
    pub fn silent(len: NonZeroUsize) -> Self {
        Self {
            samples: vec![0.0; len.get()].into_boxed_slice(),
            at: 0,
        }
    }

    /// One tick, `(o, xₙ) = f(xₙ₋ₗₑₙ)`: `f` is handed the sample written `len` ticks ago and answers this tick's
    /// output and the sample to write in its place.
    pub fn feed<O>(&mut self, f: impl FnOnce(f32) -> (O, f32)) -> O {
        let (out, next) = f(self.samples[self.at]);
        self.samples[self.at] = next;
        self.at = if self.at + 1 == self.samples.len() {
            0
        } else {
            self.at + 1
        };
        out
    }
}

impl Reset for DelayLine {
    fn reset(&mut self) {
        self.samples.fill(0.0);
        self.at = 0;
    }
}

/// The one thing that owns a clock and steps a machine on it, one tick at a time or a block the sound card asks for.
pub struct Runner<C> {
    next: u64,
    clock: PhantomData<fn() -> C>,
}

impl<C: Clock> Default for Runner<C> {
    fn default() -> Self {
        Self {
            next: 0,
            clock: PhantomData,
        }
    }
}

impl<C: Clock> Runner<C> {
    /// The next tick.
    pub fn step<M: Machine<Clock = C>>(&mut self, machine: &mut M, input: M::In) -> M::Out {
        let tick = Tick {
            n: self.next,
            clock: PhantomData,
        };
        self.next += 1;
        machine.step(tick, input)
    }

    /// One tick a sample of `input`, each output written into `output`.
    pub fn run<M: Machine<Clock = C>>(
        &mut self,
        machine: &mut M,
        input: &[M::In],
        output: &mut [M::Out],
    ) where
        M::In: Copy,
    {
        let len = input.len().min(output.len());
        let ticks = Ticks {
            first: self.next,
            len,
            clock: PhantomData,
        };
        self.next += len as u64;
        machine.run(ticks, input, output);
    }
}

/// A record whose every field is a machine on one clock, stepped once each tick: the product, written as one
/// machine whose input and output are records of the same fields, and whose reset resets each. It cannot forget a
/// field, since each record names them all.
#[macro_export]
macro_rules! product {
    ($vis:vis struct $name:ident, $input:ident, $output:ident on $clock:ty { $($field:ident: $ty:ty),* $(,)? }) => {
        $vis struct $name { $(pub $field: $ty),* }
        $vis struct $input { $(pub $field: <$ty as $crate::Machine>::In),* }
        $vis struct $output { $(pub $field: <$ty as $crate::Machine>::Out),* }
        impl $crate::Machine for $name {
            type Clock = $clock;
            type In = $input;
            type Out = $output;
            fn step(&mut self, tick: $crate::Tick<$clock>, input: $input) -> $output {
                $output { $($field: self.$field.step(tick, input.$field)),* }
            }
        }
        impl $crate::Reset for $name {
            fn reset(&mut self) {
                $($crate::Reset::reset(&mut self.$field);)*
            }
        }
    };
}
