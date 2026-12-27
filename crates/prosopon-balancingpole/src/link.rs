//! What lies between two clocks: a way through the air that is late, swaps and loses, and the ear at its end.

use std::collections::VecDeque;

use clocked::{Clock, Full, Latest, Machine, Periodic, Queue, Read, Tick, Write, latest, queue};
use scene::Time;

use crate::reading::{ClockMap, Pair, Reading, Turn};
use crate::world::Truth;

/// So many messages of one part are on their way at once, and so many wait at the ear. One more is lost.
const ROOM: usize = 256;
/// A beat arrives after at most so many milliseconds, or never.
const QUICK: u64 = 2;
/// What the ear is told of that. It is wider by the millisecond in which the world does one thing after another, and by
/// one for clocks that run fast.
const QUICK_SECONDS: f64 = 0.004;

/// A trouble of the way, from the next message on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Weather {
    /// Every message takes so many milliseconds.
    Late(u16),
    /// The next one takes so many more, so that later ones overtake it.
    Hold(u16),
    /// So many are lost.
    Lose(u16),
}

/// The end at which clock `A` speaks. Time in the air is the world's.
pub struct Air<A, B, T> {
    /// One turn in so many is sent.
    every: u64,
    late: u16,
    hold: u16,
    lose: u16,
    /// With the tick of their arrival, the first to arrive first.
    flying: VecDeque<(u64, Reading<A, Turn<T>>)>,
    beat: Option<(u64, Time<A>)>,
    beats: Write<Truth, Latest<Time<A>>>,
    letters: Write<Truth, Queue<Reading<A, Turn<T>>, ROOM>>,
    to: std::marker::PhantomData<fn() -> B>,
}

/// The end at which clock `B` listens.
pub struct Ear<A, B, T> {
    beats: Read<B, Latest<Time<A>>>,
    heard: Time<A>,
    looked: Time<B>,
    letters: Read<B, Queue<Reading<A, Turn<T>>, ROOM>>,
}

/// A way from clock `A` to clock `B` that takes `late` milliseconds and carries one turn in `every`.
#[must_use]
pub fn link<A, B, T>(late: u16, every: u64) -> (Air<A, B, T>, Ear<A, B, T>)
where
    A: Clock + Copy + Send,
    B: Clock,
    T: Copy + Send,
{
    let (put_beat, beats) = latest(Time::ZERO);
    let (put_letter, letters) = queue();
    (
        Air {
            every,
            late,
            hold: 0,
            lose: 0,
            flying: VecDeque::with_capacity(ROOM),
            beat: None,
            beats: put_beat,
            letters: put_letter,
            to: std::marker::PhantomData,
        },
        Ear {
            beats,
            heard: Time::ZERO,
            looked: Time::ZERO,
            letters,
        },
    )
}

impl<A: Periodic + Copy, B, T: Copy> Air<A, B, T> {
    pub const fn turn(&mut self, weather: Weather) {
        match weather {
            Weather::Late(ms) => self.late = ms,
            Weather::Hold(ms) => self.hold = ms,
            Weather::Lose(count) => self.lose = count,
        }
    }

    /// What a part made of its turn, with the time of it. About eight times a second its time goes along as a beat.
    pub fn send(&mut self, now: Tick<Truth>, turn: Tick<A>, made: Turn<T>) {
        if !turn.n().is_multiple_of(self.every) {
            return;
        }
        if self.lose > 0 {
            self.lose -= 1;
            return;
        }
        let hold = std::mem::take(&mut self.hold);
        let at = Time::of(turn);
        if turn.n().is_multiple_of(u64::from(A::RATE / 8).max(1)) {
            self.beat = Some((now.n() + (1 + u64::from(hold)).min(QUICK), at));
        }
        if self.flying.len() < ROOM {
            let due = now.n() + u64::from(self.late.saturating_add(hold).max(1));
            let place = self.flying.partition_point(|&(other, _)| other <= due);
            self.flying.insert(place, (due, Reading::new(at, made)));
        }
    }

    /// What has arrived by now is laid at the ear.
    pub fn pass(&mut self, now: Tick<Truth>) {
        if let Some((_, beat)) = self.beat.take_if(|&mut (due, _)| due <= now.n()) {
            self.beats.put(now, beat);
        }
        while let Some((_, letter)) = self.flying.pop_front_if(|&mut (due, _)| due <= now.n()) {
            match self.letters.push(now, letter) {
                Ok(()) | Err(Full(_)) => {}
            }
        }
    }
}

impl<A: Clock + Copy, B: Periodic, T> Ear<A, B, T> {
    /// A pair, when a beat came since the last look: it was sent after that look, or a quick way's time before it.
    pub fn look(&mut self, turn: Tick<B>) -> Option<Pair<A, B>> {
        let now = Time::of(turn);
        let there = self.beats.read(turn);
        let pair = (there > self.heard).then_some(Pair {
            there,
            from: self.looked + -QUICK_SECONDS,
            to: now,
        });
        self.heard = there;
        self.looked = now;
        pair
    }

    /// The next message that waits.
    pub fn next(&mut self, turn: Tick<B>) -> Option<Reading<A, Turn<T>>> {
        self.letters.pop(turn)
    }
}

/// The newest message by the time at which it was true, whichever came last.
pub struct Newest<A, B, T> {
    ear: Ear<A, B, T>,
    map: ClockMap<A, B>,
    letter: Reading<A, Turn<T>>,
}

impl<A: Clock + Copy, B: Clock + Copy, T> Newest<A, B, T> {
    #[must_use]
    pub const fn new(ear: Ear<A, B, T>) -> Self {
        Self {
            ear,
            map: ClockMap::together(),
            letter: Reading::new(Time::ZERO, Turn::Missed),
        }
    }
}

impl<A: Clock + Copy, B: Periodic + Copy, T: Copy> Machine for Newest<A, B, T> {
    type Clock = B;
    type In<'t> = ();
    type Out = Reading<B, Turn<T>>;

    fn step(&mut self, turn: Tick<B>, (): ()) -> Self::Out {
        if let Some(pair) = self.ear.look(turn) {
            self.map.meet(pair);
        }
        while let Some(letter) = self.ear.next(turn) {
            if letter.when().at > self.letter.when().at {
                self.letter = letter;
            }
        }
        self.letter.on(&self.map)
    }
}
