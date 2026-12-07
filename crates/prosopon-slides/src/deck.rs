use crate::address::Number;

/// What a slide shows, in the framework's view vocabulary. A Typst page replaces this once the
/// framework can typeset one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Part {
    Title(String),
    Heading(String),
    Words(String),
    Bullets(Vec<String>),
    Code(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Slide {
    pub parts: Vec<Part>,
    pub notes: String,
}

/// The slides in order. A deck has a first slide, so every place in it names a slide.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Deck {
    slides: Vec<Slide>,
}

/// A slide of a deck. It holds the deck's last index beside its own, so [`Place::next`] and
/// [`Place::back`] stop at the ends without being given the deck, and only a deck makes one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
    index: usize,
    last: usize,
}

/// What follows a slide.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Upcoming<'a> {
    Slide(&'a Slide),
    End,
}

impl Deck {
    #[must_use]
    pub fn new(first: Slide, rest: Vec<Slide>) -> Self {
        let mut slides = vec![first];
        slides.extend(rest);
        Self { slides }
    }

    #[must_use]
    pub fn count(&self) -> usize {
        self.slides.len()
    }

    #[must_use]
    pub fn first(&self) -> Place {
        self.place(Number::FIRST)
    }

    /// The slide a number names, or the nearest one when the deck has none of that number.
    #[must_use]
    pub fn place(&self, number: Number) -> Place {
        let last = self.slides.len() - 1;
        Place {
            index: number.index().min(last),
            last,
        }
    }

    /// `at` must come from this deck.
    #[must_use]
    pub fn slide(&self, at: Place) -> &Slide {
        &self.slides[at.index]
    }

    #[must_use]
    pub fn after(&self, at: Place) -> Upcoming<'_> {
        self.slides
            .get(at.index + 1)
            .map_or(Upcoming::End, Upcoming::Slide)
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
}
