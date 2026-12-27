//! A queue and a newest value whose two ends are in two memories, as a page and the audio thread of a browser are. Between
//! them is a port, which carries messages, keeps their order and loses none. It has no capacity and tells nobody when it is
//! full.
//!
//! **Every value counts: a queue.** The reader's memory has the whole of a [`Queue`](crate::Queue): whoever hears the port pushes each value that comes.
//! The writer has [`Sends`], which is the two counts of a queue's writer, with the count of values popped as the port last
//! told it ([`Write::popped`](crate::Write::popped)). That count is late and never too high, so the queue has a place for
//! every value sent, and what the reader pops is what was sent, in order.
//!
//! **Only the newest counts.** The writer has [`Tells`]. The reader has no type: every letter that comes is news, and it
//! answers each with the letter's number.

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
    /// Permission to send one value, unless `N` are not known to be popped. One dropped unused sends nothing.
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

/// A value and the number of the letter that carries it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Versioned<T> {
    pub at: u64,
    pub value: T,
}

/// The writer of a newest value for one reader in another memory. It is a plain value, as [`Sends`] is. At most one letter
/// is on its way: a value that comes meanwhile waits, and a newer one takes its place.
///
/// A program that uses an answer only while it is about the value now has to call [`due`](Self::due) in the step of each
/// answer. The value that was answered last is never due, so without that call a value that was left and came back can wait
/// for ever.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tells<T> {
    value: T,
    way: Way<T>,
}

/// The last letter, and whether it was answered.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Way<T> {
    Read(Versioned<T>),
    Sent(Versioned<T>),
}

impl<T: Clone + PartialEq> Tells<T> {
    /// What both ends begin with. It counts as letter 0, answered, and is not sent.
    pub fn new(value: T) -> Self {
        Self {
            way: Way::Read(Versioned {
                at: 0,
                value: value.clone(),
            }),
            value,
        }
    }

    pub fn set(&mut self, value: T) {
        self.value = value;
    }

    /// The value now.
    pub fn value(&self) -> &T {
        &self.value
    }

    /// The letter to send: none while one is on its way, or when the last answer was about this value.
    #[must_use = "the letter counts as sent"]
    pub fn due(&mut self) -> Option<Versioned<T>> {
        let Way::Read(last) = &self.way else {
            return None;
        };
        if last.value == self.value {
            return None;
        }
        let letter = Versioned {
            at: last.at + 1,
            value: self.value.clone(),
        };
        self.way = Way::Sent(letter.clone());
        Some(letter)
    }

    /// The reader answered letter `at`, or can never answer it: the value that the answer is about. None, and no change,
    /// for any letter but the one on its way.
    pub fn read(&mut self, at: u64) -> Option<T> {
        let Way::Sent(letter) = &self.way else {
            return None;
        };
        if letter.at != at {
            return None;
        }
        let letter = letter.clone();
        self.way = Way::Read(letter.clone());
        Some(letter.value)
    }
}

impl<T: Clone + PartialEq + Default> Default for Tells<T> {
    fn default() -> Self {
        Self::new(T::default())
    }
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;

    use proptest::prelude::*;

    use super::*;
    use crate::{Clock, Runner, laws, queue};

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

    /// A turn of a page that tells its value to a function in another memory.
    #[derive(Clone, Copy, Debug)]
    enum Told {
        Set(u8),
        Frame,
        /// The function hears the oldest letter and answers it.
        There,
        /// The page hears the oldest answer.
        Back,
        /// The function's thread ends. The page hears that the open letter has no answer, and still hears what the thread
        /// said before.
        Gone,
    }

    /// What the page knows of a value: the function's answer to it, or that there is none.
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Known {
        Answer(u8),
        CouldNot(u8),
    }

    #[derive(Clone)]
    struct Page {
        value: Tells<u8>,
        known: Known,
        there: VecDeque<Versioned<u8>>,
        back: VecDeque<Versioned<u8>>,
        /// The letter that has no answer yet.
        open: Option<Versioned<u8>>,
        /// The last letter that was answered.
        answered: Versioned<u8>,
    }

    impl Page {
        fn new() -> Self {
            Self {
                value: Tells::new(0),
                known: Known::Answer(0),
                there: VecDeque::new(),
                back: VecDeque::new(),
                open: None,
                answered: Versioned { at: 0, value: 0 },
            }
        }

        fn send(&mut self) {
            if let Some(letter) = self.value.due() {
                assert_eq!(self.open, None, "one letter at a time");
                assert_ne!(
                    letter.value, self.answered.value,
                    "what was answered last is not sent"
                );
                assert_eq!(letter.at, self.answered.at + 1);
                self.open = Some(letter.clone());
                self.there.push_back(letter);
            }
        }

        fn hear(&mut self, at: u64, known: impl Fn(u8) -> Known) {
            let before = self.value.clone();
            match self.value.read(at) {
                Some(about) => {
                    self.answered = Versioned { at, value: about };
                    assert_eq!(self.open.take().as_ref(), Some(&self.answered));
                    if about == *self.value.value() {
                        self.known = known(about);
                    }
                }
                None => {
                    assert!(self.open.as_ref().is_none_or(|open| open.at != at));
                    assert_eq!(self.value, before);
                }
            }
            self.send();
        }

        fn play(&mut self, turn: Told) {
            match turn {
                Told::Set(value) => self.value.set(value),
                Told::Frame => self.send(),
                Told::There => self.back.extend(self.there.pop_front()),
                Told::Back => {
                    if let Some(answer) = self.back.pop_front() {
                        self.hear(answer.at, |_| Known::Answer(answer.value));
                    }
                }
                Told::Gone => {
                    self.there.clear();
                    if let Some(open) = self.open.clone() {
                        self.hear(open.at, Known::CouldNot);
                    }
                }
            }
        }
    }

    /// Over every order of turns: one letter at a time is on its way, the value that was answered last is not sent, an
    /// answer is about the value of its letter, and once everything has arrived the page has the answer for the value
    /// now, as with the function in its own memory, or knows that the function could not.
    #[test]
    fn a_newest_value_ends_as_in_one_memory() {
        use Told::{Back, Frame, Gone, Set, There};
        laws::every_order(
            &Page::new(),
            &[Set(0), Set(1), Set(2), Frame, There, Back, Gone],
            6,
            &Page::play,
            &mut |page, turns| {
                let mut end = page.clone();
                for turn in [Frame, There, Back].repeat(turns.len() + 1) {
                    end.play(turn);
                }
                let now = *end.value.value();
                let gone = turns.iter().any(|turn| matches!(turn, Gone));
                assert!(
                    end.known == Known::Answer(now) || gone && end.known == Known::CouldNot(now),
                    "{turns:?} ends with {:?} for {now}",
                    end.known
                );
            },
        );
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
