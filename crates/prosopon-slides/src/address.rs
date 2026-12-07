use prodrome_json::FromJson;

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

/// What the host tells the page of the address: its fragment, as `location.hash` holds it.
#[derive(Debug, Clone, FromJson)]
pub struct Address {
    pub hash: String,
}

impl Address {
    #[must_use]
    pub fn number(&self) -> Option<Number> {
        Number::read(&self.hash)
    }
}
