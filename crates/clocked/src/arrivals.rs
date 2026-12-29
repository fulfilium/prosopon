//! A queue before the circuit that takes what is due: what the queue holds for a tick reaches the circuit as a slice.

use crate::wiring::{Hears, Placed, Wire, Wiring};
use crate::{Circuit, Clock, Queue, Read, Tick};

/// `circuit` behind `queue`. At each tick it takes the oldest values while `due` holds of them and steps the circuit
/// with them in the order they were written. A value that is not due holds back those behind it. One tick takes at most
/// `N`, the queue's length, so a value written while it takes can wait for the next.
pub struct Arrivals<C, E, const N: usize, M> {
    queue: Read<C, Queue<E, N>>,
    due: fn(&E, Tick<C>) -> bool,
    now: Vec<E>,
    pub circuit: M,
}

impl<C, E, const N: usize, M> Arrivals<C, E, N, M> {
    #[must_use]
    pub fn new(queue: Read<C, Queue<E, N>>, due: fn(&E, Tick<C>) -> bool, circuit: M) -> Self {
        Self {
            queue,
            due,
            now: Vec::with_capacity(N),
            circuit,
        }
    }
}

impl<C: Clock, E, const N: usize, M> Circuit for Arrivals<C, E, N, M>
where
    M: for<'t> Circuit<Clock = C, In<'t> = &'t [E]>,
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
        self.circuit.step(tick, &self.now)
    }

    fn wiring(&self) -> Wiring {
        let queue = Placed {
            name: "queue".to_owned(),
            hears: Hears::Each(Vec::new()),
            wiring: self.queue.wiring(),
        };
        let circuit = Placed {
            name: "circuit".to_owned(),
            hears: Hears::One(vec![Wire::Part(0)]),
            wiring: self.circuit.wiring(),
        };
        Wiring::parts::<Self>(&[], vec![queue, circuit], vec![Wire::Part(1)])
    }
}
