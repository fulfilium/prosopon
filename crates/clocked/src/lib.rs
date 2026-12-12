//! Machines on clocks, as `docs/design-machines.md` defines them. A machine is a causal function from a stream of
//! inputs to a stream of outputs, one of each per tick of its clock, plus a reading of its state. Only a runner makes
//! ticks; machines compose by pipe, product and feedback through a delay; two clocks meet only through a buffer.
//! The law kit in [`laws`] is how a machine shows it is one.

use std::marker::PhantomData;

mod buffer;
mod delay;
mod fixed;
mod keyed;
pub mod laws;
mod pool;
#[cfg(test)]
mod tests;

pub use buffer::{
    Ends, Full, Kind, Latest, Lerp, Lerped, Queue, Read, Room, Write, latest, lerp, queue,
};
pub use delay::{DelayLine, Prev};
pub use fixed::{Alpha, Due, Fixed};
pub use keyed::Keyed;
pub use pool::{Id, Pool};

/// A domain of ticks t₀ < t₁ < …, named by a type. Two clocks at one rate are still two clocks: two sound cards at
/// 48 kHz drift. A value of the type is the clock's driver (a sound card, a display, or a test standing in for one),
/// and a [`Runner`] takes it by value.
pub trait Clock: 'static {}

/// A clock whose tick `n` falls at `n / RATE` seconds.
pub trait Periodic: Clock {
    const RATE: u32;
}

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

/// The ticks of one block, in order. Only a runner makes one, so a machine that holds a tick cannot make the ticks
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

    pub(crate) fn step<M: Machine<Clock = C>>(
        &mut self,
        machine: &mut M,
        input: M::In<'_>,
    ) -> M::Out {
        let tick = Tick::at(self.next);
        self.next += 1;
        machine.step(tick, input)
    }
}

/// A causal function from a stream of `In` to a stream of `Out`, one of each per tick of `Clock`; `&mut self` is
/// the state it threads from one tick to the next. `In` may borrow for the tick (`&'t S`, a version of a store an
/// owner lends its parts); `Out` is owned, since it outlives the tick.
pub trait Machine {
    type Clock: Clock;
    type In<'t>;
    type Out;

    fn step(&mut self, tick: Tick<Self::Clock>, input: Self::In<'_>) -> Self::Out;

    /// One tick for each input. A machine may override this to hold its scalars in locals for the block, taking
    /// its ticks from [`Ticks::each`].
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
}

/// What a machine shows between its steps: a reading of its state alone, which takes no input and steps nothing, so
/// a runner reads it once a block, as often as another clock samples it. A reading taken during tick n reflects the
/// steps up to n − 1, so wiring it into an input closes no loop within a tick.
pub trait Readout: Machine {
    type Reading;
    fn reading(&self) -> Self::Reading;
}

/// A part: a machine whose input each tick is the store its owner lent it for the tick, and one event. Its output is
/// a decision the owner folds, and its reading shows its state. A part composes with others by routing: a parent's
/// event names the one child it is for, and the parent lends each child only its own part of the store.
pub trait Part: Readout + Reset + for<'t> Machine<In<'t> = (Self::Lent<'t>, Self::Ev)> {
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

/// The one thing that owns a clock and makes its ticks: it holds the clock's driver, and steps a machine one tick
/// at a time or a block at a time.
pub struct Runner<C> {
    driver: C,
    mint: Mint<C>,
}

impl<C: Clock> Runner<C> {
    /// The runner of `driver`'s clock, from tick 0.
    #[must_use]
    pub const fn new(driver: C) -> Self {
        Self {
            driver,
            mint: Mint::new(),
        }
    }

    /// The clock's driver, which the runner owns: a sound card is asked for its next block through it.
    pub fn driver(&mut self) -> &mut C {
        &mut self.driver
    }

    /// The next `len` ticks, for a machine's own [`Machine::run`].
    pub fn block(&mut self, len: usize) -> Ticks<C> {
        self.mint.block(len)
    }

    /// The next tick.
    pub fn step<M: Machine<Clock = C>>(&mut self, machine: &mut M, input: M::In<'_>) -> M::Out {
        self.mint.step(machine, input)
    }

    /// One tick for each input, each output written in its place.
    pub fn run<'t, M: Machine<Clock = C>>(
        &mut self,
        machine: &mut M,
        input: &[M::In<'t>],
        output: &mut [M::Out],
    ) where
        M::In<'t>: Copy,
    {
        let ticks = self.mint.block(input.len());
        machine.run(ticks, input, output);
    }
}

/// Pipe, `a ▷ b`: `a`'s output is `b`'s input at the same tick, and the state is the pair.
pub struct Pipe<A, B>(pub A, pub B);

impl<A: Machine, B> Machine for Pipe<A, B>
where
    B: for<'t> Machine<Clock = A::Clock, In<'t> = A::Out>,
{
    type Clock = A::Clock;
    type In<'t> = A::In<'t>;
    type Out = B::Out;
    fn step(&mut self, tick: Tick<Self::Clock>, input: A::In<'_>) -> B::Out {
        let between = self.0.step(tick, input);
        self.1.step(tick, between)
    }
}

impl<A: Reset, B: Reset> Reset for Pipe<A, B> {
    fn reset(&mut self) {
        self.0.reset();
        self.1.reset();
    }
}

/// Product, `a ⊗ b`: a pair of machines on one clock is a machine of pairs, each part stepped on its own input.
impl<A: Machine, B: Machine<Clock = A::Clock>> Machine for (A, B) {
    type Clock = A::Clock;
    type In<'t> = (A::In<'t>, B::In<'t>);
    type Out = (A::Out, B::Out);
    fn step(&mut self, tick: Tick<Self::Clock>, (a, b): Self::In<'_>) -> Self::Out {
        (self.0.step(tick, a), self.1.step(tick, b))
    }
}

impl<A: Reset, B: Reset> Reset for (A, B) {
    fn reset(&mut self) {
        self.0.reset();
        self.1.reset();
    }
}

/// A pair's reading is the pair of its parts' readings.
impl<A: Readout, B: Readout<Clock = A::Clock>> Readout for (A, B) {
    type Reading = (A::Reading, B::Reading);
    fn reading(&self) -> Self::Reading {
        (self.0.reading(), self.1.reading())
    }
}

/// Product of `N`: an array of machines is a machine of arrays, the parts stepped in index order.
impl<M: Machine, const N: usize> Machine for [M; N] {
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

/// A record whose every field is a machine on one clock, stepped once a tick in the order written: the product,
/// written as one machine whose input and output are records of the same fields, and whose reset resets each. It
/// cannot forget a field, since each record names them all. A fourth name declares the record of the fields'
/// readings, and makes the product a [`Readout`] whose reading is that record.
#[macro_export]
macro_rules! product {
    ($vis:vis struct $name:ident, $input:ident, $output:ident on $clock:ty { $($field:ident: $ty:ty),* $(,)? }) => {
        $crate::product!(@machine $vis struct $name, $input, $output on $clock { $($field: $ty),* });
    };
    ($vis:vis struct $name:ident, $input:ident, $output:ident, $reading:ident on $clock:ty { $($field:ident: $ty:ty),* $(,)? }) => {
        $crate::product!(@machine $vis struct $name, $input, $output on $clock { $($field: $ty),* });
        $vis struct $reading { $(pub $field: <$ty as $crate::Readout>::Reading),* }
        impl $crate::Readout for $name {
            type Reading = $reading;
            fn reading(&self) -> $reading {
                $reading { $($field: $crate::Readout::reading(&self.$field)),* }
            }
        }
    };
    (@machine $vis:vis struct $name:ident, $input:ident, $output:ident on $clock:ty { $($field:ident: $ty:ty),* }) => {
        $vis struct $name { $(pub $field: $ty),* }
        $vis struct $input<'t> { $(pub $field: <$ty as $crate::Machine>::In<'t>),* }
        $vis struct $output { $(pub $field: <$ty as $crate::Machine>::Out),* }
        impl $crate::Machine for $name {
            type Clock = $clock;
            type In<'t> = $input<'t>;
            type Out = $output;
            fn step(&mut self, tick: $crate::Tick<$clock>, input: $input<'_>) -> $output {
                $output { $($field: $crate::Machine::step(&mut self.$field, tick, input.$field)),* }
            }
        }
        impl $crate::Reset for $name {
            fn reset(&mut self) {
                $($crate::Reset::reset(&mut self.$field);)*
            }
        }
    };
}
