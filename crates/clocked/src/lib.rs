//! Circuits on clocks, as `docs/design-circuits.md` defines them. A circuit is a causal function from a stream of
//! inputs to a stream of outputs, one of each per tick of its clock, plus a reading of its state. Only a runner makes
//! ticks; circuits compose by pipe, product (a derived struct) and feedback through a delay; two clocks meet only through a buffer.
//! The law kit in [`laws`] is how a circuit shows it is one.

use std::marker::PhantomData;

mod arrivals;
mod buffer;
mod delay;
mod fixed;
mod keyed;
mod lanes;
pub mod laws;
pub mod log;
mod pool;
mod port;
#[cfg(test)]
mod tests;
mod timed;
pub mod wiring;

pub use arrivals::Arrivals;
pub use buffer::{Ends, Full, Kind, Latest, Queue, Read, Room, Write, latest, queue};
pub use delay::{DelayLine, Prev};
pub use fixed::{Due, Fixed};
pub use keyed::Keyed;
pub use lanes::{Lanes, Scalar, Together};
pub use pool::{Id, Pool};
pub use port::{Crosses, Permission, Sends, Tells, Versioned};
pub use timed::Timed;
use wiring::{Answers, Hears, Placed, Wire};
pub use wiring::{Delay, Wiring};

/// A domain of ticks t₀ < t₁ < …, named by a type. Two clocks at one rate are still two clocks: two sound cards at
/// 48 kHz drift. A value of the type is the clock's driver (a sound card, a display, or a test standing in for one),
/// and a [`Runner`] takes it by value.
pub trait Clock: 'static {}

/// A clock whose tick `n` falls at `n / RATE` seconds.
pub trait Periodic: Clock {
    const RATE: u32;
}

/// The clock of a page: tick `n` is the `n`th event that a circuit hears, at whatever time it came.
pub struct Events;
impl Clock for Events {}

/// The `n`th tick of `C`. Only a runner of `C` makes one, so only a circuit on `C` can be stepped with it.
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

/// The ticks of one block, in order. Only a runner makes one, so a circuit that holds a tick cannot make the ticks
/// after it.
#[must_use = "ticks not stepped are lost: the runner has counted them"]
pub struct Ticks<C> {
    first: u64,
    len: usize,
    clock: PhantomData<fn() -> C>,
}

impl<C> Ticks<C> {
    #[must_use]
    pub fn len(&self) -> usize {
        self.len
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// The first `mid` ticks and the rest, as a sound card's blocks cut a longer run. `mid` is at most the block's
    /// length, as for a slice.
    pub fn split_at(self, mid: usize) -> (Ticks<C>, Ticks<C>) {
        assert!(mid <= self.len, "a block splits within its length");
        (
            Ticks {
                first: self.first,
                len: mid,
                clock: PhantomData,
            },
            Ticks {
                first: self.first + mid as u64,
                len: self.len - mid,
                clock: PhantomData,
            },
        )
    }

    /// Each tick with its input and the place for its output. The block holds one input and one output a tick, so
    /// both slices must be as long as the block.
    pub fn each<'a, I, O>(
        self,
        input: &'a [I],
        output: &'a mut [O],
    ) -> impl Iterator<Item = (Tick<C>, &'a I, &'a mut O)> {
        assert_eq!(input.len(), self.len, "one input a tick");
        assert_eq!(output.len(), self.len, "one output a tick");
        let first = self.first;
        input
            .iter()
            .zip(output)
            .enumerate()
            .map(move |(at, (x, out))| (Tick::at(first + at as u64), x, out))
    }
}

/// The block's ticks in order, for a part that needs only the tick: a behaviour sampled at each.
impl<C> IntoIterator for Ticks<C> {
    type Item = Tick<C>;
    type IntoIter = std::iter::Map<std::ops::Range<u64>, fn(u64) -> Tick<C>>;
    fn into_iter(self) -> Self::IntoIter {
        (self.first..self.first + self.len as u64).map(Tick::at)
    }
}

impl<C> Tick<C> {
    const fn at(n: u64) -> Self {
        Self {
            n,
            clock: PhantomData,
        }
    }
}

/// The count of ticks made so far: what a runner and the law kit's stand-in runners share.
pub(crate) struct Mint<C> {
    next: u64,
    clock: PhantomData<fn() -> C>,
}

impl<C> Mint<C> {
    pub(crate) const fn new() -> Self {
        Self {
            next: 0,
            clock: PhantomData,
        }
    }

    pub(crate) fn block(&mut self, len: usize) -> Ticks<C> {
        let ticks = Ticks {
            first: self.next,
            len,
            clock: PhantomData,
        };
        self.next += len as u64;
        ticks
    }

    fn tick(&mut self) -> Tick<C> {
        let tick = Tick::at(self.next);
        self.next += 1;
        tick
    }

    pub(crate) fn step<M: Circuit<Clock = C>>(
        &mut self,
        circuit: &mut M,
        input: M::In<'_>,
    ) -> M::Out {
        let tick = self.tick();
        circuit.step(tick, input)
    }
}

/// A causal function from a stream of `In` to a stream of `Out`, one of each per tick of `Clock`; `&mut self` is
/// the state it threads from one tick to the next. `In` may borrow for the tick (`&'t S`, a version of a store an
/// owner lends its parts); `Out` is owned, since it outlives the tick.
///
/// This is the trait of a step written in Rust, and `circuits::Circuit` is a circuit written down as data.
pub trait Circuit {
    type Clock: Clock;
    type In<'t>;
    type Out;

    fn step(&mut self, tick: Tick<Self::Clock>, input: Self::In<'_>) -> Self::Out;

    /// One tick for each input. A circuit may override this to hold its scalars in locals for the block, taking
    /// its ticks from [`Ticks::each`]. Input that is empty at most ticks is a [`Timed`] list.
    fn run<'t>(
        &mut self,
        ticks: Ticks<Self::Clock>,
        input: &[Self::In<'t>],
        output: &mut [Self::Out],
    ) where
        Self::In<'t>: Copy,
    {
        for (tick, x, out) in ticks.each(input, output) {
            *out = self.step(tick, *x);
        }
    }

    /// Its parts by name, who hears whom, on which clock and how late. A circuit written by hand is a box with the
    /// name of its type, and its author writes nothing; a joining piece gives its parts.
    ///
    /// **A part written by hand that holds a [`Prev`] or a [`DelayLine`] and says nothing is described as answering
    /// at once, which is too short.** It says its delay with [`Wiring::part`]:
    /// [`laws::delay_is_as_described`] finds one that does not.
    fn wiring(&self) -> Wiring {
        Wiring::part::<Self>(Answers::All(Delay::After(0)))
    }
}

/// What a circuit shows between its steps: a reading of its state alone, which takes no input and steps nothing, so
/// a runner reads it once a block, as often as another clock samples it. A reading taken during tick n reflects the
/// steps up to n − 1, so wiring it into an input closes no loop within a tick.
pub trait Readout: Circuit {
    type Reading;
    fn reading(&self) -> Self::Reading;
}

/// A part: a circuit whose input each tick is the store its owner lent it for the tick, and one event. Its output is
/// a decision the owner folds, and its reading shows its state. A part composes with others by routing: a parent's
/// event names the one child it is for, and the parent lends each child only its own part of the store.
pub trait Part: Readout + Reset + for<'t> Circuit<In<'t> = (Self::Lent<'t>, Self::Ev)> {
    /// The store as the part is lent it for a tick: `&'t S`, or a record of borrows taken from its owner's store.
    type Lent<'t>;
    type Ev;
}

/// The answer to an event or an id whose target is not there: a pool's slot freed since, a key a keyed list no longer
/// holds, or a variant a sum is not in. Such an event steps nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gone;

/// Running state back to rest, in place: configuration and storage stay, nothing is allocated. Clearing a take,
/// recycling a pool's slot, replaying from the start and leaving a page are each a reset.
pub trait Reset {
    fn reset(&mut self);
}

/// The one thing that owns a clock and makes its ticks: it holds the clock's driver, and steps a circuit one tick
/// at a time or a block at a time.
pub struct Runner<C> {
    driver: C,
    /// The device's count of ticks at this clock's tick 0.
    began: u64,
    mint: Mint<C>,
}

impl<C: Clock> Runner<C> {
    /// The runner of `driver`'s clock, from tick 0.
    #[must_use]
    pub const fn new(driver: C) -> Self {
        Self::starting(driver, 0)
    }

    /// The runner of `driver`'s clock whose tick 0 is the tick `at` of the device, which began to count before.
    #[must_use]
    pub const fn starting(driver: C, at: u64) -> Self {
        Self {
            driver,
            began: at,
            mint: Mint::new(),
        }
    }

    /// The clock's driver, which the runner owns: a sound card is asked for its next block through it.
    pub fn driver(&mut self) -> &mut C {
        &mut self.driver
    }

    /// The next `len` ticks, for a circuit's own [`Circuit::run`].
    pub fn block(&mut self, len: usize) -> Ticks<C> {
        self.mint.block(len)
    }

    /// The next tick, for a buffer's end: a program that steps this clock from outside writes and reads with it. No circuit
    /// steps at that tick, so the far ends of a sounding circuit's buffers have a clock and a runner of their own.
    pub fn tick(&mut self) -> Tick<C> {
        self.mint.tick()
    }

    /// One tick of `circuit`.
    pub fn step<M: Circuit<Clock = C>>(&mut self, circuit: &mut M, input: M::In<'_>) -> M::Out {
        self.mint.step(circuit, input)
    }

    /// One tick for each input, each output written in its place.
    pub fn run<'t, M: Circuit<Clock = C>>(
        &mut self,
        circuit: &mut M,
        input: &[M::In<'t>],
        output: &mut [M::Out],
    ) where
        M::In<'t>: Copy,
    {
        let ticks = self.mint.block(input.len());
        circuit.run(ticks, input, output);
    }

    /// The ticks that the device left out before its own tick `at`, where its next block begins. They pass like every
    /// other, and nobody hears their outputs. `input` is what the circuit's input holds at each of them: `|tick|
    /// events.at(tick)` for a [`Timed`] list, and a value of rest for what only the device can fill, like a microphone.
    ///
    /// Call it before each block, and before a microphone's block goes into a queue: a left-out tick takes from a queue too.
    /// Where the device left out nothing, or gives the place of its last block again, no tick passes. The ticks pass one by
    /// one, which is the circuit's own [`Circuit::run`] for one that keeps [`laws::blocks_join`].
    pub fn catch_up<'t, M: Circuit<Clock = C>>(
        &mut self,
        at: u64,
        circuit: &mut M,
        mut input: impl FnMut(Tick<C>) -> M::In<'t>,
    ) {
        for _ in self.began + self.mint.next..at {
            let tick = self.tick();
            circuit.step(tick, input(tick));
        }
    }
}

/// Pipe, `a ▷ b`: `a`'s output is `b`'s input at the same tick, and the state is the pair.
pub struct Pipe<A, B>(pub A, pub B);

impl<A: Circuit, B> Circuit for Pipe<A, B>
where
    B: for<'t> Circuit<Clock = A::Clock, In<'t> = A::Out>,
{
    type Clock = A::Clock;
    type In<'t> = A::In<'t>;
    type Out = B::Out;
    fn step(&mut self, tick: Tick<Self::Clock>, input: A::In<'_>) -> B::Out {
        let between = self.0.step(tick, input);
        self.1.step(tick, between)
    }

    fn wiring(&self) -> Wiring {
        let first = Placed {
            name: "first".to_owned(),
            hears: Hears::Same,
            wiring: self.0.wiring(),
        };
        let second = Placed {
            name: "second".to_owned(),
            hears: Hears::One(vec![Wire::Part(0)]),
            wiring: self.1.wiring(),
        };
        Wiring::parts::<Self>(&["input"], vec![first, second], vec![Wire::Part(1)])
    }
}

impl<A: Reset, B: Reset> Reset for Pipe<A, B> {
    fn reset(&mut self) {
        self.0.reset();
        self.1.reset();
    }
}

/// A pipe's reading: each stage's reading, named by its place in the pipe.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PipeReading<A, B> {
    pub first: A,
    pub second: B,
}

impl<A: Readout, B> Readout for Pipe<A, B>
where
    B: Readout + for<'t> Circuit<Clock = A::Clock, In<'t> = A::Out>,
{
    type Reading = PipeReading<A::Reading, B::Reading>;
    fn reading(&self) -> Self::Reading {
        PipeReading {
            first: self.0.reading(),
            second: self.1.reading(),
        }
    }
}

/// An array of circuits is a circuit of arrays, the parts stepped in index order. Use it only where the parts are
/// interchangeable and the index means nothing else, as the voices of a looper do; parts that differ are the fields of
/// a struct, and parts named by identity are a [`Keyed`] list. Thousands of small equal parts that
/// take one input are this product too, held in columns: [`Together`].
impl<M: Circuit, const N: usize> Circuit for [M; N] {
    type Clock = M::Clock;
    type In<'t> = [M::In<'t>; N];
    type Out = [M::Out; N];
    fn step(&mut self, tick: Tick<Self::Clock>, input: Self::In<'_>) -> Self::Out {
        let mut at = 0;
        input.map(|x| {
            let out = self[at].step(tick, x);
            at += 1;
            out
        })
    }

    fn wiring(&self) -> Wiring {
        let parts = self.iter().enumerate().map(|(at, part)| Placed {
            name: at.to_string(),
            hears: Hears::One(vec![Wire::InputAt(at)]),
            wiring: part.wiring(),
        });
        let out = (0..N).map(Wire::Part).collect();
        Wiring::parts::<Self>(&[], parts.collect(), out)
    }
}

impl<M: Reset, const N: usize> Reset for [M; N] {
    fn reset(&mut self) {
        self.iter_mut().for_each(Reset::reset);
    }
}

/// An array's reading is the array of its parts' readings.
impl<M: Readout, const N: usize> Readout for [M; N] {
    type Reading = [M::Reading; N];
    fn reading(&self) -> Self::Reading {
        self.each_ref().map(Readout::reading)
    }
}
