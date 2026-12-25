use prodrome_json::FromJson;
use serde::Serialize;
use ts_rs::TS;

use crate::model::View;

/// A slide as a person counts it, from 1, and as the address writes it (`#7`). It is what was
/// read, so it may name a slide the deck does not have.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, FromJson, TS)]
#[ts(type = "number")]
pub struct Number(usize);

impl Number {
    pub const FIRST: Number = Number(1);

    #[must_use]
    pub fn of(index: usize) -> Self {
        Number(index.saturating_add(1))
    }

    /// The index this number names, where 0 and 1 name the first slide.
    #[must_use]
    pub fn index(self) -> usize {
        self.0.saturating_sub(1)
    }

    #[must_use]
    pub fn get(self) -> usize {
        self.0
    }

    /// Digits and nothing else: no sign, no space, no name.
    fn digits(text: &str) -> Option<Self> {
        if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        text.parse().ok().map(Number)
    }
}

/// The name of a deck, which the store keeps its place under: letters, digits, `-` and `_`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Name(String);

impl Name {
    fn read(text: &str) -> Option<Self> {
        let word = |b: u8| b.is_ascii_alphanumeric() || b == b'-' || b == b'_';
        (!text.is_empty() && text.bytes().all(word)).then(|| Name(text.to_owned()))
    }

    /// Where the store takes a write of the deck's place.
    #[must_use]
    pub fn place(&self) -> String {
        format!("/place/{}", self.0)
    }

    /// Where the store sends the deck's place, now and at every write.
    #[must_use]
    pub fn stream(&self) -> String {
        format!("/place/{}/stream", self.0)
    }
}

/// Whether the place is this page's own, or a store's, which every page of the same deck name
/// shares and which decides it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Sharing {
    Alone,
    With(Name),
}

impl Sharing {
    /// The address that holds `number`: `#7`, or `#name/7` where a store has the place.
    #[must_use]
    pub fn href(&self, number: Number) -> String {
        match self {
            Sharing::Alone => format!("#{}", number.0),
            Sharing::With(name) => format!("#{}/{}", name.0, number.0),
        }
    }
}

/// What a fragment says: `#7`, or `#name/7`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Located {
    pub sharing: Sharing,
    pub number: Number,
}

impl Located {
    #[must_use]
    pub fn first() -> Self {
        Located {
            sharing: Sharing::Alone,
            number: Number::FIRST,
        }
    }

    /// Anything else (`#intro`, `#name`, `#name/`, `#+7`, empty) says nothing.
    #[must_use]
    pub fn read(hash: &str) -> Option<Self> {
        let rest = hash.strip_prefix('#')?;
        match rest.split_once('/') {
            None => Number::digits(rest).map(|number| Located {
                sharing: Sharing::Alone,
                number,
            }),
            Some((name, digits)) => Some(Located {
                sharing: Sharing::With(Name::read(name)?),
                number: Number::digits(digits)?,
            }),
        }
    }
}

/// The address the page opens at: its fragment and its query, as `location.hash` and
/// `location.search` hold them.
#[derive(Debug, Clone, FromJson)]
pub struct Address {
    pub hash: String,
    pub search: String,
}

impl Address {
    #[must_use]
    pub fn located(&self) -> Option<Located> {
        Located::read(&self.hash)
    }

    /// The view the page opens in: the remote when the query says `view=remote`, the audience's
    /// otherwise.
    #[must_use]
    pub fn view(&self) -> View {
        let asked = self
            .search
            .strip_prefix('?')
            .is_some_and(|query| query.split('&').any(|pair| pair == "view=remote"));
        if asked { View::Remote } else { View::Audience }
    }
}
