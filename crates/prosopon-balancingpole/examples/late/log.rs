//! The piece that `docs/late-values.md` proposes, as a sketch: the state of a set of events, corrected a few steps at a time.

use std::collections::VecDeque;

/// An event at its place, and the state after it.
struct Slot<K, E, S> {
    key: K,
    event: E,
    after: S,
}

/// The first `right` states are the fold of what is known now. The next, up to `front`, are as they were before the last
/// events came late, and pass over those. From `front` on nothing is folded.
pub struct Log<K, E, S> {
    step: fn(S, &K, &E) -> S,
    settled: S,
    /// What is before this is settled, or is about to be.
    open: K,
    slots: VecDeque<Slot<K, E, S>>,
    right: usize,
    front: usize,
}

/// The state at a key.
pub enum Now<S> {
    /// It is the fold of every event up to that key.
    Whole(S),
    Behind(Behind<S>),
}

/// Two states that are not the fold of every event, and what is left to do.
pub struct Behind<S> {
    /// It has the newest events, and passes over those that came late.
    pub was: S,
    /// It has every event up to a key before the first that came late, and none after that.
    pub right: S,
    /// So many events have to be folded before the state is whole.
    pub left: usize,
}

/// An event that is not in the log.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// Its place is settled.
    Settled,
    /// The log is behind, so it cannot settle, and has no more room.
    Full,
}

impl<K: Ord + Copy, E: PartialEq, S: Copy> Log<K, E, S> {
    pub const SLOT: usize = size_of::<Slot<K, E, S>>();

    pub fn new(start: S, open: K, room: usize, step: fn(S, &K, &E) -> S) -> Self {
        Self {
            step,
            settled: start,
            open,
            slots: VecDeque::with_capacity(room),
            right: 0,
            front: 0,
        }
    }

    fn before(&self, at: usize) -> S {
        at.checked_sub(1)
            .map_or(self.settled, |last| self.slots[last].after)
    }

    /// It takes no step.
    pub fn insert(&mut self, key: K, event: E) -> Result<(), Refused> {
        if key < self.open {
            return Err(Refused::Settled);
        }
        if self.slots.len() == self.slots.capacity() {
            return Err(Refused::Full);
        }
        let at = self.slots.partition_point(|slot| slot.key < key);
        let after = self.before(at);
        self.slots.insert(at, Slot { key, event, after });
        self.right = self.right.min(at);
        if at < self.front {
            self.front += 1;
        }
        Ok(())
    }

    /// The log of what `place` makes of each event. It takes no step. Its cost grows with how
    /// many events change places, and how far.
    pub fn moved(&mut self, place: impl Fn(&E) -> (K, E)) {
        for at in 0..self.slots.len() {
            let slot = &mut self.slots[at];
            let (key, event) = place(&slot.event);
            let moved = key != slot.key || event != slot.event;
            (slot.key, slot.event) = (key, event);
            let late = at >= self.front;
            let mut to = at;
            while to > 0 && self.slots[to].key < self.slots[to - 1].key {
                self.slots.swap(to, to - 1);
                if !late {
                    // Each place keeps the state that was there. An event that is not folded yet has none to leave.
                    let (one, other) = (self.slots[to].after, self.slots[to - 1].after);
                    self.slots[to].after = other;
                    self.slots[to - 1].after = one;
                }
                to -= 1;
            }
            if late && to < self.front {
                self.slots[to].after = self.before(to);
                self.front += 1;
            }
            if moved || to < at {
                self.right = self.right.min(to);
            }
        }
    }

    /// At most `n` steps: first to the newest event, then from the first that is not right. How many it took.
    pub fn advance(&mut self, n: usize) -> usize {
        for taken in 0..n {
            let len = self.slots.len();
            let at = if self.front < len {
                self.front
            } else {
                self.right
            };
            if at == len {
                return taken;
            }
            let before = self.before(at);
            let slot = &mut self.slots[at];
            slot.after = (self.step)(before, &slot.key, &slot.event);
            if at == self.right {
                self.right += 1;
            }
            self.front = self.front.max(at + 1);
        }
        n
    }

    /// Nothing before `open` is heard from now on. What is before it goes as soon as it is right.
    pub fn settle(&mut self, open: K) {
        self.open = self.open.max(open);
        while self.right > 0 && self.slots[0].key < self.open {
            self.settled = self.slots[0].after;
            self.slots.pop_front();
            self.right -= 1;
            self.front -= 1;
        }
    }

    pub fn at(&self, key: &K) -> Now<S> {
        let come = self.slots.partition_point(|slot| slot.key <= *key);
        if come <= self.right {
            Now::Whole(self.before(come))
        } else {
            Now::Behind(Behind {
                was: self.before(come.min(self.front)),
                right: self.before(self.right),
                left: self.slots.len() - self.right,
            })
        }
    }

    pub fn len(&self) -> usize {
        self.slots.len()
    }

    pub fn left(&self) -> usize {
        self.slots.len() - self.right
    }
}
