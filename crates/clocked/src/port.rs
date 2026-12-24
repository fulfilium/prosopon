//! A queue whose two ends are in two memories, as a page and the audio thread of a browser are. Between them is a port,
//! which carries bytes, keeps their order and loses none. It has no capacity and tells nobody when it is full.
//!
//! The reader's memory has the whole of a [`Queue`](crate::Queue): whoever hears the port pushes each value that comes.
//! The writer has [`Sends`], which is the two counts of a queue's writer, with the count of values popped as the port last
//! told it ([`Write::popped`](crate::Write::popped)). That count is late and never too high, so the queue has a place for
//! every value sent, and what the reader pops is what was sent, in order.

use std::marker::PhantomData;

/// A value that crosses between two memories as `LEN` bytes. `arrive` of what `depart` wrote is the value.
pub trait Crosses: Sized {
    const LEN: usize;

    /// Writes the value into the first `LEN` bytes of `out`.
    ///
    /// # Panics
    /// When `out` is shorter.
    fn depart(&self, out: &mut [u8]);

    /// The value that the first `LEN` of `bytes` are; nothing when they are none.
    fn arrive(bytes: &[u8]) -> Option<Self>;
}

macro_rules! numbers {
    ($($number:ty),*) => {$(
        impl Crosses for $number {
            const LEN: usize = size_of::<$number>();
            fn depart(&self, out: &mut [u8]) {
                out[..Self::LEN].copy_from_slice(&self.to_le_bytes());
            }
            fn arrive(bytes: &[u8]) -> Option<Self> {
                bytes.first_chunk().map(|bytes| Self::from_le_bytes(*bytes))
            }
        }
    )*};
}
numbers!(u8, u16, u32, u64, i8, i16, i32, i64, f32, f64);

/// The one after the other.
impl<A: Crosses, B: Crosses> Crosses for (A, B) {
    const LEN: usize = A::LEN + B::LEN;
    fn depart(&self, out: &mut [u8]) {
        let (a, b) = out.split_at_mut(A::LEN);
        self.0.depart(a);
        self.1.depart(b);
    }
    fn arrive(bytes: &[u8]) -> Option<Self> {
        let (a, b) = bytes.split_at_checked(A::LEN)?;
        Some((A::arrive(a)?, B::arrive(b)?))
    }
}

/// The writer of a `Queue<T, N>` in another memory. It takes no tick and is a plain value, because a page's program has no
/// runner and its model is cloned; of two clones, one goes on.
#[derive(Clone)]
pub struct Sends<T, const N: usize> {
    sent: u32,
    popped: u32,
    value: PhantomData<fn(T)>,
}

impl<T, const N: usize> Default for Sends<T, N> {
    fn default() -> Self {
        Self {
            sent: 0,
            popped: 0,
            value: PhantomData,
        }
    }
}

impl<T: Crosses, const N: usize> Sends<T, N> {
    /// Permission to send one value, unless `N` are not known to be popped. One dropped unused sends nothing. With one
    /// place, a writer that makes its value when it has the permission sends the latest.
    pub fn reserve(&mut self) -> Option<Permission<'_, T, N>> {
        ((self.sent.wrapping_sub(self.popped) as usize) < N).then_some(Permission { end: self })
    }

    /// The port told how many values the reader has popped, as [`Write::popped`](crate::Write::popped) counts them.
    pub fn popped(&mut self, count: u32) {
        self.popped = count;
    }
}

/// Permission to send one value; see [`Sends::reserve`].
pub struct Permission<'a, T, const N: usize> {
    end: &'a mut Sends<T, N>,
}

impl<T: Crosses, const N: usize> Permission<'_, T, N> {
    /// Writes the message, for the port to carry, into the first `T::LEN` bytes of `out`.
    ///
    /// # Panics
    /// When `out` is shorter.
    pub fn send(self, value: &T, out: &mut [u8]) {
        value.depart(out);
        self.end.sent = self.end.sent.wrapping_add(1);
    }
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;

    use proptest::prelude::*;

    use super::*;
    use crate::{Clock, Runner, queue};

    struct Port;
    impl Clock for Port {}
    struct Reader;
    impl Clock for Reader {}

    /// Whose turn it is.
    #[derive(Clone, Copy, Debug)]
    enum Turn {
        Send,
        Deliver,
        Pop,
        Count,
        Hear,
    }

    /// Each value is its place in the order, and is due at the reader's tick of that number.
    type Value = (u64, (u8, f32));

    /// Whatever the order of the turns: what the reader has popped is a prefix of what was sent, each value at its time or
    /// later; each value that arrives has a place; and a send is refused exactly while `N` are not known to be popped.
    fn reads_as_one_queue<const N: usize>(turns: Vec<Turn>) -> Result<(), TestCaseError> {
        let mut sends = Sends::<Value, N>::default();
        let (mut filled, mut read) = queue::<Port, Reader, Value, N>();
        let (mut hears, mut reads) = (Runner::new(Port), Runner::new(Reader));
        let (mut there, mut back) = (VecDeque::new(), VecDeque::new());
        let (mut sent, mut popped, mut known) = (Vec::<Value>::new(), Vec::new(), 0);
        // At the end the reader has turns enough to pop all that is on its way.
        let rest = [Turn::Deliver, Turn::Pop].repeat(turns.len() + N);
        for turn in turns.into_iter().chain(rest) {
            match turn {
                Turn::Send => {
                    let permission = sends.reserve();
                    prop_assert_eq!(permission.is_some(), sent.len() - known < N);
                    if let Some(permission) = permission {
                        let value = (sent.len() as u64, (7, 0.5));
                        let mut bytes = [0; Value::LEN];
                        permission.send(&value, &mut bytes);
                        there.push_back(bytes);
                        sent.push(value);
                    }
                }
                Turn::Deliver => {
                    if let Some(bytes) = there.pop_front() {
                        let pushed =
                            Value::arrive(&bytes).map(|value| filled.push(hears.tick(), value));
                        prop_assert_eq!(pushed, Some(Ok(())));
                    }
                }
                Turn::Pop => {
                    let t = reads.tick();
                    popped.extend(read.pop_if(t, |(due, _)| *due <= t.n()));
                    prop_assert!(sent.starts_with(&popped));
                    prop_assert!(popped.last().is_none_or(|(due, _)| *due <= t.n()));
                }
                Turn::Count => back.push_back((filled.popped(hears.tick()), popped.len())),
                Turn::Hear => {
                    if let Some((count, of)) = back.pop_front() {
                        sends.popped(count);
                        known = of;
                    }
                }
            }
        }
        prop_assert_eq!(popped, sent);
        Ok(())
    }

    proptest! {
        #[test]
        fn a_queue_across_a_port_is_a_queue(turns in proptest::collection::vec(
            proptest::sample::select(vec![Turn::Send, Turn::Send, Turn::Deliver, Turn::Pop, Turn::Count, Turn::Hear]),
            0..400,
        )) {
            reads_as_one_queue::<1>(turns.clone())?;
            reads_as_one_queue::<3>(turns)?;
        }
    }
}
