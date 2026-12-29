//! The pool: the product whose number of parts changes at run time, within a capacity fixed at start.

use crate::wiring::{Hears, Placed, Wire, Wiring};
use crate::{Circuit, Full, Gone, Reset, Tick};

/// `N` circuits made at start, each busy or free. A spawn takes a free one, already at rest; freeing one resets it in
/// place, so neither allocates. Busy circuits step in index order; a free one is not stepped.
#[derive(Clone)]
pub struct Pool<M, const N: usize> {
    slots: [Slot<M>; N],
}

#[derive(Clone)]
struct Slot<M> {
    generation: u64,
    held: Held,
    circuit: M,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Held {
    Free,
    Busy,
}

/// A busy slot, as one spawn made it: once the slot is freed the id is gone, even after the slot is spawned again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Id {
    index: usize,
    generation: u64,
}

impl<M: Reset, const N: usize> Pool<M, N> {
    /// `N` circuits from `make`, every slot free.
    pub fn new(mut make: impl FnMut() -> M) -> Self {
        Self {
            slots: [(); N].map(|()| Slot {
                generation: 0,
                held: Held::Free,
                circuit: make(),
            }),
        }
    }

    /// The first free slot, now busy; `Full` when all `N` are.
    pub fn spawn(&mut self) -> Result<Id, Full<()>> {
        let (index, slot) = self
            .slots
            .iter_mut()
            .enumerate()
            .find(|(_, slot)| slot.held == Held::Free)
            .ok_or(Full(()))?;
        slot.held = Held::Busy;
        Ok(Id {
            index,
            generation: slot.generation,
        })
    }

    /// Frees `id`'s slot, its circuit back at rest.
    pub fn free(&mut self, id: Id) -> Result<(), Gone> {
        self.busy(id)?.release();
        Ok(())
    }

    pub fn get(&self, id: Id) -> Result<&M, Gone> {
        let slot = self.slots.get(id.index).ok_or(Gone)?;
        slot.spawned(id).then_some(&slot.circuit).ok_or(Gone)
    }

    /// Frees every busy slot whose id `keep` refuses.
    pub(crate) fn retain(&mut self, mut keep: impl FnMut(Id) -> bool) {
        for (index, slot) in self.slots.iter_mut().enumerate() {
            let id = Id {
                index,
                generation: slot.generation,
            };
            if slot.held == Held::Busy && !keep(id) {
                slot.release();
            }
        }
    }

    /// The circuit of a busy slot whose id the crate holds and has not freed.
    pub(crate) fn held(&self, id: Id) -> &M {
        &self.slots[id.index].circuit
    }

    pub(crate) fn held_mut(&mut self, id: Id) -> &mut M {
        &mut self.slots[id.index].circuit
    }

    fn busy(&mut self, id: Id) -> Result<&mut Slot<M>, Gone> {
        let slot = self.slots.get_mut(id.index).ok_or(Gone)?;
        if slot.spawned(id) {
            Ok(slot)
        } else {
            Err(Gone)
        }
    }
}

impl<M> Slot<M> {
    /// Whether `id` was given by this slot's current spawn.
    fn spawned(&self, id: Id) -> bool {
        self.held == Held::Busy && self.generation == id.generation
    }
}

impl<M: Reset> Slot<M> {
    /// Free, the circuit back at rest, and every id given before gone.
    fn release(&mut self) {
        self.circuit.reset();
        self.held = Held::Free;
        self.generation += 1;
    }
}

/// Each busy circuit steps on the input at its index, and answers its output there; a free slot answers `None`.
impl<M: Circuit, const N: usize> Circuit for Pool<M, N> {
    type Clock = M::Clock;
    type In<'t> = [M::In<'t>; N];
    type Out = [Option<M::Out>; N];
    fn step(&mut self, tick: Tick<Self::Clock>, input: Self::In<'_>) -> Self::Out {
        let mut at = 0;
        input.map(|x| {
            let slot = &mut self.slots[at];
            at += 1;
            match slot.held {
                Held::Busy => Some(slot.circuit.step(tick, x)),
                Held::Free => None,
            }
        })
    }

    /// A free slot steps nothing, so it hears nothing.
    fn wiring(&self) -> Wiring {
        let parts = self.slots.iter().enumerate().map(|(at, slot)| Placed {
            name: at.to_string(),
            hears: match slot.held {
                Held::Busy => Hears::One(vec![Wire::InputAt(at)]),
                Held::Free => Hears::Each(Vec::new()),
            },
            wiring: slot.circuit.wiring(),
        });
        let out = (0..N).map(Wire::Part).collect();
        Wiring::parts::<Self>(&[], parts.collect(), out)
    }
}

/// Every slot freed, as at start; the ids given before are gone.
impl<M: Reset, const N: usize> Reset for Pool<M, N> {
    fn reset(&mut self) {
        self.retain(|_| false);
    }
}
