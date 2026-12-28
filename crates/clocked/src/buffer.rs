//! Buffers between clocks: the only place two clocks meet, and so the only place nondeterminism enters; a replay
//! records what each read end gave. Each is a writing end on one clock and a reading end on another, safe to move to
//! the thread that runs each clock, with no lock and no allocation after it is made. A latest's payload is `Copy`,
//! since its reader may read one slot again; a queue's payload moves through it, so it may own storage, such as a
//! typeset layer.

use crate::{Clock, Machine};
use std::cell::UnsafeCell;
use std::marker::PhantomData;
use std::mem::MaybeUninit;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, AtomicUsize, Ordering};

use crate::{Alpha, Periodic, Tick};

/// The writing end of a buffer of kind `K`, on clock `C`: each write takes a tick of `C`.
pub struct Write<C, K: Kind> {
    end: K::Writer,
    clock: PhantomData<fn() -> C>,
}

/// The reading end of a buffer of kind `K`, on clock `C`: each read takes a tick of `C`.
pub struct Read<C, K: Kind> {
    end: K::Reader,
    clock: PhantomData<fn() -> C>,
}

/// A kind of buffer: what each end holds.
pub trait Kind {
    type Writer;
    type Reader;
}

/// A buffer's two ends: written on `A`, read on `B`.
pub type Ends<A, B, K> = (Write<A, K>, Read<B, K>);

fn ends<A, B, K: Kind>(writer: K::Writer, reader: K::Reader) -> Ends<A, B, K> {
    (
        Write {
            end: writer,
            clock: PhantomData,
        },
        Read {
            end: reader,
            clock: PhantomData,
        },
    )
}

/// The reader sees the last value written at or before its read, and may miss values between its reads.
pub struct Latest<T>(PhantomData<T>);

/// Three slots: the writer owns one, the reader owns one, and the third is handed between them. `back` holds the
/// index of the handed slot, and `FRESH` when the writer has handed it since the reader last took it.
struct Triple<T> {
    slots: [UnsafeCell<T>; 3],
    back: AtomicU8,
}

const INDEX: u8 = 0b11;
const FRESH: u8 = 0b100;

// SAFETY: each slot is owned by exactly one of the writer, the reader and `back` at a time, and an owner changes only
// through `back`'s swaps, which order the writes to a slot before the reads of it.
unsafe impl<T: Send> Sync for Triple<T> {}

pub struct LatestWriter<T> {
    triple: Arc<Triple<T>>,
    at: u8,
}

pub struct LatestReader<T> {
    triple: Arc<Triple<T>>,
    at: u8,
}

impl<T> Kind for Latest<T> {
    type Writer = LatestWriter<T>;
    type Reader = LatestReader<T>;
}

/// A buffer from `A` to `B` that keeps the latest value; `first` is read until a value is written.
#[must_use]
pub fn latest<A, B, T: Copy + Send>(first: T) -> Ends<A, B, Latest<T>> {
    let triple = Arc::new(Triple {
        slots: [first; 3].map(UnsafeCell::new),
        back: AtomicU8::new(2),
    });
    ends(
        LatestWriter {
            triple: Arc::clone(&triple),
            at: 0,
        },
        LatestReader { triple, at: 1 },
    )
}

impl<T: Copy> LatestWriter<T> {
    fn put(&mut self, value: T) {
        // SAFETY: the writer owns slot `at`.
        unsafe { *self.triple.slots[usize::from(self.at)].get() = value };
        self.at = self.triple.back.swap(self.at | FRESH, Ordering::AcqRel) & INDEX;
    }
}

impl<T: Copy> LatestReader<T> {
    fn take(&mut self) -> Option<T> {
        (self.triple.back.load(Ordering::Relaxed) & FRESH != 0).then(|| {
            self.at = self.triple.back.swap(self.at, Ordering::AcqRel) & INDEX;
            self.last()
        })
    }

    fn read(&mut self) -> T {
        self.take().unwrap_or_else(|| self.last())
    }

    fn last(&self) -> T {
        // SAFETY: the reader owns slot `at`.
        unsafe { *self.triple.slots[usize::from(self.at)].get() }
    }
}

impl<C, T: Copy> Write<C, Latest<T>> {
    pub fn put(&mut self, _: Tick<C>, value: T) {
        self.end.put(value);
    }
}

impl<C, T: Copy> Read<C, Latest<T>> {
    pub fn read(&mut self, _: Tick<C>) -> T {
        self.end.read()
    }

    /// The last value written since the last `read` or `take`, if one was.
    pub fn take(&mut self, _: Tick<C>) -> Option<T> {
        self.end.take()
    }
}

/// The reader gets each value once, in the order written; a writer `N` values ahead is answered `Full`.
pub struct Queue<T, const N: usize>(PhantomData<T>);

/// `N` slots, and how many values have been written (`tail`) and read (`head`), each counted by its own end and
/// published to the other.
struct Ring<T, const N: usize> {
    slots: [UnsafeCell<MaybeUninit<T>>; N],
    head: AtomicUsize,
    tail: AtomicUsize,
}

// SAFETY: the writer writes only slots the reader has published as read, and the reader reads only slots the writer
// has published as written; the release and acquire on `head` and `tail` order those accesses.
unsafe impl<T: Send, const N: usize> Sync for Ring<T, N> {}

/// The values written and never read are dropped with the ring, once both ends are gone.
impl<T, const N: usize> Drop for Ring<T, N> {
    fn drop(&mut self) {
        let tail = *self.tail.get_mut();
        let mut at = *self.head.get_mut();
        while at != tail {
            // SAFETY: the slots from `head` to `tail` were written and not read.
            unsafe { self.slots[at % N].get_mut().assume_init_drop() };
            at = at.wrapping_add(1);
        }
    }
}

pub struct QueueWriter<T, const N: usize> {
    ring: Arc<Ring<T, N>>,
    tail: usize,
}

pub struct QueueReader<T, const N: usize> {
    ring: Arc<Ring<T, N>>,
    head: usize,
}

impl<T, const N: usize> Kind for Queue<T, N> {
    type Writer = QueueWriter<T, N>;
    type Reader = QueueReader<T, N>;
}

/// A buffer from `A` to `B` holding at most `N` values not yet read.
#[must_use]
pub fn queue<A, B, T: Send, const N: usize>() -> Ends<A, B, Queue<T, N>> {
    const { assert!(N > 0, "a queue holds at least one value") };
    let ring = Arc::new(Ring {
        slots: [(); N].map(|()| UnsafeCell::new(MaybeUninit::uninit())),
        head: AtomicUsize::new(0),
        tail: AtomicUsize::new(0),
    });
    ends(
        QueueWriter {
            ring: Arc::clone(&ring),
            tail: 0,
        },
        QueueReader { ring, head: 0 },
    )
}

/// A queue's answer when it holds `N` values not yet read: the value pushed, handed back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Full<T>(pub T);

impl<C, T, const N: usize> Write<C, Queue<T, N>> {
    pub fn push(&mut self, t: Tick<C>, value: T) -> Result<(), Full<T>> {
        match self.reserve(t) {
            Some(room) => {
                room.put(value);
                Ok(())
            }
            None => Err(Full(value)),
        }
    }

    /// Room for one value, when the queue holds fewer than `N`: a writer that makes its value only once it knows the
    /// value will fit asks for room first. Room dropped unused writes nothing.
    pub fn reserve(&mut self, _: Tick<C>) -> Option<Room<'_, T, N>> {
        let end = &mut self.end;
        (end.tail.wrapping_sub(end.ring.head.load(Ordering::Acquire)) < N).then_some(Room { end })
    }

    /// How many values the reader has popped, modulo 2³²: what a port carries back to [`Sends`](crate::Sends).
    #[must_use]
    #[expect(clippy::cast_possible_truncation, reason = "the count is modulo 2³²")]
    pub fn popped(&self, _: Tick<C>) -> u32 {
        self.end.ring.head.load(Ordering::Acquire) as u32
    }
}

/// Room in a queue for one value; see [`Write::reserve`].
pub struct Room<'a, T, const N: usize> {
    end: &'a mut QueueWriter<T, N>,
}

impl<T, const N: usize> Room<'_, T, N> {
    pub fn put(self, value: T) {
        let end = self.end;
        // SAFETY: the slot was read, or never written, and the reader does not touch it until `tail` passes it.
        unsafe { (*end.ring.slots[end.tail % N].get()).write(value) };
        end.tail = end.tail.wrapping_add(1);
        end.ring.tail.store(end.tail, Ordering::Release);
    }
}

/// The reading end of a queue is a source: each tick it gives the oldest value, if there is one.
impl<C: Clock, T, const N: usize> Machine for Read<C, Queue<T, N>> {
    type Clock = C;
    type In<'t> = ();
    type Out = Option<T>;

    fn step(&mut self, tick: Tick<C>, (): ()) -> Option<T> {
        self.pop(tick)
    }
}

impl<C, T, const N: usize> Read<C, Queue<T, N>> {
    /// The oldest value written and not yet read, if any.
    pub fn pop(&mut self, t: Tick<C>) -> Option<T> {
        self.pop_if(t, |_| true)
    }

    /// The oldest value written and not yet read, if it is `due`. One that is not stays the oldest, keeps its place, and
    /// holds back those behind it.
    pub fn pop_if(&mut self, _: Tick<C>, due: impl FnOnce(&T) -> bool) -> Option<T> {
        let end = &mut self.end;
        if end.head == end.ring.tail.load(Ordering::Acquire) {
            return None;
        }
        let slot = end.ring.slots[end.head % N].get();
        // SAFETY: the writer published this slot as written, and does not touch it until `head` passes it.
        if !due(unsafe { (*slot).assume_init_ref() }) {
            return None;
        }
        // SAFETY: as above, and `head` passes the slot next, so it is read out once.
        let value = unsafe { (*slot).assume_init_read() };
        end.head = end.head.wrapping_add(1);
        end.ring.head.store(end.head, Ordering::Release);
        Some(value)
    }
}

/// A value that can be interpolated: `lerp(a, b, 0) = a` and `lerp(a, b, 1) = b`.
pub trait Lerp: Copy {
    #[must_use]
    fn lerp(self, to: Self, alpha: f32) -> Self;
}

impl Lerp for f32 {
    fn lerp(self, to: f32, alpha: f32) -> f32 {
        self + (to - self) * alpha
    }
}

/// The reader sees the stream of the periodic clock `A` as a line through its last two values, at a fraction of
/// `A`'s tick: a frame draws a fixed-step machine between its last two steps, one step behind.
pub struct Lerped<A, T>(PhantomData<(fn() -> A, T)>);

pub struct LerpedWriter<T> {
    latest: LatestWriter<(T, T)>,
    last: T,
}

impl<A, T> Kind for Lerped<A, T> {
    type Writer = LerpedWriter<T>;
    type Reader = LatestReader<(T, T)>;
}

/// A buffer from the periodic `A` to `B` that interpolates `A`'s last two values; both are `first` until written.
#[must_use]
pub fn lerp<A: Periodic, B, T: Lerp + Send>(first: T) -> Ends<A, B, Lerped<A, T>> {
    let (Write { end: latest, .. }, Read { end: reader, .. }) =
        latest::<A, B, (T, T)>((first, first));
    ends(
        LerpedWriter {
            latest,
            last: first,
        },
        reader,
    )
}

impl<A, T: Lerp> Write<A, Lerped<A, T>> {
    pub fn put(&mut self, _: Tick<A>, value: T) {
        let end = &mut self.end;
        end.latest.put((end.last, value));
        end.last = value;
    }
}

impl<A, B, T: Lerp> Read<B, Lerped<A, T>> {
    /// The line through `A`'s last two values at `alpha`, `A`'s fraction of a tick since its last.
    pub fn read(&mut self, _: Tick<B>, alpha: Alpha<A>) -> T {
        let (before, last) = self.end.read();
        before.lerp(last, alpha.get())
    }
}
