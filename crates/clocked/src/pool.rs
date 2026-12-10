//! The pool: the product whose number of parts changes at run time, within a capacity fixed at start.

use crate::{Full, Machine, Reset, Tick};

/// `N` machines made at start, each busy or free. A spawn takes a free one, already at rest; freeing one resets it in
/// place, so neither allocates. Busy machines step in index order; a free one is not stepped.
pub struct Pool<M, const N: usize> {
    slots: [Slot<M>; N],
}

struct Slot<M> {
    generation: u64,
    held: Held,
    machine: M,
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

/// The answer to an id whose slot has been freed since.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gone;

impl<M: Reset, const N: usize> Pool<M, N> {
    /// `N` machines from `make`, every slot free.
    pub fn new(mut make: impl FnMut() -> M) -> Self {
        Self {
            slots: [(); N].map(|()| Slot {
                generation: 0,
                held: Held::Free,
                machine: make(),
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

    /// Frees `id`'s slot, its machine back at rest.
    pub fn free(&mut self, id: Id) -> Result<(), Gone> {
        let slot = self.busy(id)?;
        slot.machine.reset();
        slot.held = Held::Free;
        slot.generation += 1;
        Ok(())
    }

    pub fn get(&self, id: Id) -> Result<&M, Gone> {
        let slot = self.slots.get(id.index).ok_or(Gone)?;
        slot.spawned(id).then_some(&slot.machine).ok_or(Gone)
    }

    pub fn get_mut(&mut self, id: Id) -> Result<&mut M, Gone> {
        self.busy(id).map(|slot| &mut slot.machine)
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

/// Each busy machine steps on the input at its index, and answers its output there; a free slot answers `None`.
impl<M: Machine, const N: usize> Machine for Pool<M, N> {
    type Clock = M::Clock;
    type In<'t> = [M::In<'t>; N];
    type Out = [Option<M::Out>; N];
    fn step(&mut self, tick: Tick<Self::Clock>, input: Self::In<'_>) -> Self::Out {
        let mut at = 0;
        input.map(|x| {
            let slot = &mut self.slots[at];
            at += 1;
            match slot.held {
                Held::Busy => Some(slot.machine.step(tick, x)),
                Held::Free => None,
            }
        })
    }
}

/// Every slot freed, as at start; the ids given before are gone.
impl<M: Reset, const N: usize> Reset for Pool<M, N> {
    fn reset(&mut self) {
        for slot in &mut self.slots {
            if slot.held == Held::Busy {
                slot.machine.reset();
                slot.held = Held::Free;
                slot.generation += 1;
            }
        }
    }
}
