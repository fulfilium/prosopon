use std::num::NonZeroUsize;

use prodrome_json::FromJson;
use ts_rs::TS;

use crate::address::Number;

/// The deck's pages as the typesetter counted them, and the notes the presenter reads beside
/// each. A deck has a first page, so every place in it names a page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Deck {
    notes: Vec<Vec<String>>,
}

/// A note the source puts on a page.
#[derive(Debug, Clone, PartialEq, Eq, FromJson, TS)]
pub struct Note {
    pub page: Number,
    pub words: String,
}

/// A page of a deck. It holds the deck's last index beside its own, so [`Place::next`] and
/// [`Place::back`] stop at the ends without being given the deck, and only a deck makes one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
    index: usize,
    last: usize,
}

/// What follows a page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Upcoming {
    Page(Place),
    End,
}

impl Deck {
    /// `count` pages, each with the notes that name it, in order.
    #[must_use]
    pub fn new(count: NonZeroUsize, notes: impl IntoIterator<Item = Note>) -> Self {
        let mut deck = Self {
            notes: vec![Vec::new(); count.get()],
        };
        for note in notes {
            if let Some(page) = deck.notes.get_mut(note.page.index()) {
                page.push(note.words);
            }
        }
        deck
    }

    #[must_use]
    pub fn count(&self) -> usize {
        self.notes.len()
    }

    /// The page a number names, or the nearest one when the deck has none of that number.
    #[must_use]
    pub fn place(&self, number: Number) -> Place {
        let last = self.notes.len() - 1;
        Place {
            index: number.index().min(last),
            last,
        }
    }

    /// `at` must come from this deck.
    #[must_use]
    pub fn notes(&self, at: Place) -> &[String] {
        &self.notes[at.index]
    }
}

impl Place {
    #[must_use]
    pub fn index(self) -> usize {
        self.index
    }

    #[must_use]
    pub fn number(self) -> Number {
        Number::of(self.index)
    }

    #[must_use]
    pub fn next(self) -> Self {
        Self {
            index: self.index.saturating_add(1).min(self.last),
            ..self
        }
    }

    #[must_use]
    pub fn back(self) -> Self {
        Self {
            index: self.index.saturating_sub(1),
            ..self
        }
    }

    #[must_use]
    pub fn after(self) -> Upcoming {
        if self.index == self.last {
            Upcoming::End
        } else {
            Upcoming::Page(self.next())
        }
    }
}
