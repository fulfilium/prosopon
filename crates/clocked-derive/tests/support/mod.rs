//! Two leaf parts on a test's own event clock, one lent a borrow and one lent a record of borrows, and the strategies
//! that make their events.

use clocked::{Clock, Machine, Part, Readout, Reset, Tick};
use proptest::prelude::*;

/// The test's event clock.
pub struct Event;
impl Clock for Event {}

/// What a counter is told.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Count {
    Up,
    Down,
}

/// A part whose state is a count, lent the step it counts by.
pub struct Counter(pub u32);

impl Machine for Counter {
    type Clock = Event;
    type In<'t> = (&'t u32, Count);
    type Out = u32;
    fn step(&mut self, _: Tick<Event>, (step, count): Self::In<'_>) -> u32 {
        self.0 = match count {
            Count::Up => self.0.saturating_add(*step),
            Count::Down => self.0.saturating_sub(*step),
        };
        self.0
    }
}

impl Readout for Counter {
    type Reading = u32;
    fn reading(&self) -> u32 {
        self.0
    }
}

impl Reset for Counter {
    fn reset(&mut self) {
        self.0 = 0;
    }
}

impl Part for Counter {
    type Lent<'t> = &'t u32;
    type Ev = Count;
}

/// What a draft is told: a letter typed, or the last one erased.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Key {
    Type(char),
    Erase,
}

/// What a draft answers.
#[derive(Clone, Debug, PartialEq)]
pub enum Said {
    /// The draft's words now.
    Now(String),
    /// A letter the limit refused.
    Refused(char),
}

/// What a draft is lent: the longest draft its owner allows, and its label, which it writes before what is typed.
#[derive(Clone, Copy)]
pub struct DraftLent<'t> {
    pub limit: usize,
    pub label: &'t str,
}

/// A part whose state is the words typed into it.
pub struct Draft(pub String);

impl Machine for Draft {
    type Clock = Event;
    type In<'t> = (DraftLent<'t>, Key);
    type Out = Said;
    fn step(&mut self, _: Tick<Event>, (lent, key): Self::In<'_>) -> Said {
        match key {
            Key::Type(letter) if self.0.chars().count() >= lent.limit => Said::Refused(letter),
            Key::Type(letter) => {
                self.0.push(letter);
                Said::Now(format!("{}: {}", lent.label, self.0))
            }
            Key::Erase => {
                self.0.pop();
                Said::Now(format!("{}: {}", lent.label, self.0))
            }
        }
    }
}

impl Readout for Draft {
    type Reading = String;
    fn reading(&self) -> String {
        self.0.clone()
    }
}

impl Reset for Draft {
    fn reset(&mut self) {
        self.0.clear();
    }
}

impl Part for Draft {
    type Lent<'t> = DraftLent<'t>;
    type Ev = Key;
}

pub fn count() -> impl Strategy<Value = Count> {
    prop_oneof![3 => Just(Count::Up), 1 => Just(Count::Down)]
}

pub fn key() -> impl Strategy<Value = Key> {
    prop_oneof![3 => prop::char::range('a', 'e').prop_map(Key::Type), 1 => Just(Key::Erase)]
}
