//! Input that is rare: what happens and at which tick, for a machine that takes what happens at a tick as a slice.

use crate::{Clock, Machine, Runner, Tick};

/// How many ticks [`Runner::run_timed`] hands to a machine's [`Machine::run`] at once. The inputs of these ticks lie on the
/// stack.
const WINDOW: usize = 64;

/// A stream of inputs that is empty at most ticks: its value at tick `n` is the slice of the events given with `n`, in the
/// order in which they were given. Tick 0 is the first tick of the runner that plays it, whatever block a tick is in.
#[derive(Clone, Debug)]
pub struct Timed<Ev> {
    /// The tick of each event, ascending. The events lie apart from their ticks, so that those of one tick are a slice.
    ticks: Vec<u64>,
    events: Vec<Ev>,
}

/// From each event with its tick, in any order.
impl<Ev> FromIterator<(u64, Ev)> for Timed<Ev> {
    fn from_iter<I: IntoIterator<Item = (u64, Ev)>>(pairs: I) -> Self {
        let mut pairs: Vec<_> = pairs.into_iter().collect();
        pairs.sort_by_key(|&(tick, _)| tick);
        let (ticks, events) = pairs.into_iter().unzip();
        Self { ticks, events }
    }
}

impl<Ev> Timed<Ev> {
    /// The events given with `tick`: the input at a tick that the device left out, for [`Runner::catch_up`].
    #[must_use]
    pub fn at<C>(&self, tick: Tick<C>) -> &[Ev] {
        let first = self.ticks.partition_point(|&at| at < tick.n());
        let count = self.ticks[first..].partition_point(|&at| at == tick.n());
        &self.events[first..first + count]
    }
}

impl<C: Clock> Runner<C> {
    /// One tick for each place of `output`: [`Runner::run`] on the inputs that `events` has at those ticks. The runner knows
    /// which ticks come next, so each block is given the same whole list. An event is never heard if its tick was over when
    /// the list was first given.
    ///
    /// The machine's `run` gets at most 64 ticks at once, so the outputs are those of `run` for each machine that keeps
    /// [`laws::blocks_join`](crate::laws::blocks_join).
    pub fn run_timed<Ev, M>(&mut self, machine: &mut M, events: &Timed<Ev>, output: &mut [M::Out])
    where
        M: for<'t> Machine<Clock = C, In<'t> = &'t [Ev]>,
    {
        for output in output.chunks_mut(WINDOW) {
            let ticks = self.block(output.len());
            let before = events.ticks.partition_point(|&tick| tick < ticks.first);
            let (mut times, mut later) = (&events.ticks[before..], &events.events[before..]);
            let mut input: [&[Ev]; WINDOW] = [&[]; WINDOW];
            let input = &mut input[..output.len()];
            for (n, now) in (ticks.first..).zip(&mut *input) {
                let count = times.iter().take_while(|&&tick| tick == n).count();
                times = &times[count..];
                (*now, later) = later.split_at(count);
            }
            machine.run(ticks, input, output);
        }
    }
}
