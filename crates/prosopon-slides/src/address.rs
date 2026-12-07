use prodrome_json::FromJson;

use crate::model::View;

/// A slide as a person counts it, from 1, and as the address writes it (`#7`). It is what was
/// read, so it may name a slide the deck does not have.
#[derive(Debug, Clone, Copy, PartialEq, Eq, FromJson)]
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

    /// A `#` and digits and nothing else: no sign, no space, no name.
    #[must_use]
    pub fn read(hash: &str) -> Option<Self> {
        let digits = hash.strip_prefix('#')?;
        if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        digits.parse().ok().map(Number)
    }

    #[must_use]
    pub fn href(self) -> String {
        format!("#{}", self.0)
    }
}

/// What the host tells the page of the address: its fragment and its query, as `location.hash`
/// and `location.search` hold them.
#[derive(Debug, Clone, FromJson)]
pub struct Address {
    pub hash: String,
    pub search: String,
}

impl Address {
    #[must_use]
    pub fn number(&self) -> Option<Number> {
        Number::read(&self.hash)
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
