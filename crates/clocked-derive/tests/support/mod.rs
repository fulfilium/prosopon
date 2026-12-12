//! Two leaf parts on a test's own event clock, one lent a borrow and one lent a record of borrows, with their views, a
//! sheet of the two, and the strategies that make their events.
#![allow(dead_code, reason = "each test uses some of the support")]

use clocked::{Clock, Machine, Part, Readout, Reset, Tick};
use clocked_derive::{Part, Views};
use proptest::prelude::*;
use viewtree::node::{el, text};
use viewtree::{Node, Tag, View};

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

/// The count, and a button for each way it moves by the step.
impl View for Counter {
    fn view(&self, step: &u32) -> Node<Count> {
        el(Tag::Div)
            .child(text(self.0.to_string()))
            .child(
                el(Tag::Button)
                    .click(Count::Up)
                    .child(format!("+{step}"))
                    .node(),
            )
            .child(
                el(Tag::Button)
                    .click(Count::Down)
                    .child(format!("-{step}"))
                    .node(),
            )
            .node()
    }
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

/// The label and the words, a button for each letter while there is room, and one that erases.
impl View for Draft {
    fn view(&self, lent: DraftLent<'_>) -> Node<Key> {
        let room = self.0.chars().count() < lent.limit;
        let letters = ('a'..='c')
            .filter(|_| room)
            .map(|letter| el(Tag::Button).click(Key::Type(letter)).node());
        el(Tag::Div)
            .child(text(format!("{}: {}", lent.label, self.0)))
            .child(letters.collect::<Vec<_>>())
            .child(el(Tag::Button).click(Key::Erase).node())
            .node()
    }
}

pub fn count() -> impl Strategy<Value = Count> {
    prop_oneof![3 => Just(Count::Up), 1 => Just(Count::Down)]
}

pub fn key() -> impl Strategy<Value = Key> {
    prop_oneof![3 => prop::char::range('a', 'e').prop_map(Key::Type), 1 => Just(Key::Erase)]
}

pub struct Store {
    pub step: u32,
    pub big_step: u32,
    pub limit: usize,
    pub label: String,
    pub inner: Inner,
}

pub struct Inner {
    pub step: u32,
    pub limit: usize,
    pub label: String,
}

pub fn store() -> Store {
    Store {
        step: 2,
        big_step: 7,
        limit: 3,
        label: "What".to_owned(),
        inner: Inner {
            step: 3,
            limit: 2,
            label: "Note".to_owned(),
        },
    }
}

/// A sheet: a counter and a draft, each lent its own part of the store.
#[derive(Part, Views)]
#[part(clock = Event, lent = Store, derive(Clone, Debug, PartialEq))]
pub struct Sheet {
    #[part(lent = |s: &Store| &s.step)]
    count: Counter,
    #[part(lent = |s: &Store| DraftLent { limit: s.limit, label: &s.label })]
    draft: Draft,
}

pub fn sheet() -> Sheet {
    Sheet {
        count: Counter(0),
        draft: Draft(String::new()),
    }
}

pub fn sheet_ev() -> impl Strategy<Value = SheetEv> {
    prop_oneof![
        count().prop_map(SheetEv::Count),
        key().prop_map(SheetEv::Draft)
    ]
}

pub fn sheet_evs() -> impl Strategy<Value = Vec<SheetEv>> {
    prop::collection::vec(sheet_ev(), 0..24)
}
