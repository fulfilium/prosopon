//! Input that is rare: what happens and at which tick, for a machine that takes what happens at a tick as a slice.

use crate::{Clock, Machine, Runner};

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
    /// The input at each of the `WINDOW` ticks from `first`.
    fn window(&self, first: u64) -> [&[Ev]; WINDOW] {
        let before = self.ticks.partition_point(|&tick| tick < first);
        let (mut ticks, mut events) = (&self.ticks[before..], &self.events[before..]);
        let mut n = first;
        std::array::from_fn(|_| {
            let count = ticks.iter().take_while(|&&tick| tick == n).count();
            let (now, later) = events.split_at(count);
            (ticks, events, n) = (&ticks[count..], later, n + 1);
            now
        })
    }
}

impl<C: Clock> Runner<C> {
    /// One tick for each place of `output`: [`Runner::run`] on the inputs that `events` has at those ticks. The runner knows
    /// which ticks come next, so each block is given the same whole list.
    pub fn run_timed<Ev, M>(&mut self, machine: &mut M, events: &Timed<Ev>, output: &mut [M::Out])
    where
        M: for<'t> Machine<Clock = C, In<'t> = &'t [Ev]>,
    {
        for output in output.chunks_mut(WINDOW) {
            let ticks = self.block(output.len());
            let input = events.window(ticks.first);
            machine.run(ticks, &input[..output.len()], output);
        }
    }
}
