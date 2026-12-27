//! A queue before the machine that takes what is due: what the queue holds for a tick reaches the machine as a slice.

use crate::wiring::{Hears, Placed, Wire, Wiring};
use crate::{Clock, Machine, Queue, Read, Tick};

/// `machine` behind `queue`. At each tick it takes the oldest values while `due` holds of them and steps the machine
/// with them in the order they were written. A value that is not due holds back those behind it. One tick takes at most
/// `N`, the queue's length, so a value written while it takes can wait for the next.
pub struct Arrivals<C, E, const N: usize, M> {
    queue: Read<C, Queue<E, N>>,
    due: fn(&E, Tick<C>) -> bool,
    now: Vec<E>,
    pub machine: M,
}

impl<C, E, const N: usize, M> Arrivals<C, E, N, M> {
    #[must_use]
    pub fn new(queue: Read<C, Queue<E, N>>, due: fn(&E, Tick<C>) -> bool, machine: M) -> Self {
        Self {
            queue,
            due,
            now: Vec::with_capacity(N),
            machine,
        }
    }
}

impl<C: Clock, E, const N: usize, M> Machine for Arrivals<C, E, N, M>
where
    M: for<'t> Machine<Clock = C, In<'t> = &'t [E]>,
{
    type Clock = C;
    type In<'t> = ();
    type Out = M::Out;

    fn step(&mut self, tick: Tick<C>, (): ()) -> M::Out {
        self.now.clear();
        let due = self.due;
        while self.now.len() < N {
            let Some(value) = self.queue.pop_if(tick, |value| due(value, tick)) else {
                break;
            };
            self.now.push(value);
        }
        self.machine.step(tick, &self.now)
    }

    fn wiring(&self) -> Wiring {
        let queue = Placed {
            name: "queue".to_owned(),
            hears: Hears::Each(Vec::new()),
            wiring: self.queue.wiring(),
        };
        let machine = Placed {
            name: "machine".to_owned(),
            hears: Hears::One(vec![Wire::Part(0)]),
            wiring: self.machine.wiring(),
        };
        Wiring::parts::<Self>(&[], vec![queue, machine], vec![Wire::Part(1)])
    }
}
