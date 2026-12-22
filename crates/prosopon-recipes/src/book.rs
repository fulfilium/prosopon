//! The box as a store keeps it: recipes by name, and how each field of a recipe is written.

use prosopon_store::records::{self, Kept, Records};

use crate::recipe::{Course, Line, Named, Recipe, Tag};

/// The recipes by name: the shared part of the page.
pub type Book = Records<Recipe>;

/// One write of the box.
pub type Change = records::Change<Recipe>;

/// What one write says of a recipe's name.
pub type Entry = records::Entry<Recipe>;

impl Kept for Recipe {
    const KIND: &'static str = "Recipe";
    const NAMED: &'static str = "recipe";
}

impl TryFrom<String> for Line {
    type Error = &'static str;

    fn try_from(words: String) -> Result<Self, Self::Error> {
        Self::of(&words).ok_or("a blank line")
    }
}

prodrome::text_literal!(Line => |line| line.words().to_owned());
prodrome::word_literal!(Tag: Tag::ALL.iter().copied() => |tag| tag.word());
prodrome::word_literal!(Course: Course::ALL.iter().copied() => |course| course.word());

/// The minutes of a recipe: a whole number of them that is not zero, or nothing.
pub(crate) mod minutes {
    use std::fmt::Display;
    use std::num::NonZeroU32;

    use prodrome::literal::codec::Literal;
    use prodrome::literal::{ProdromeError, Value};

    #[expect(
        clippy::ref_option,
        clippy::trivially_copy_pass_by_ref,
        reason = "the derive passes the field by reference"
    )]
    pub(crate) fn to_value(minutes: &Option<NonZeroU32>) -> Value {
        minutes.map(NonZeroU32::get).to_value()
    }

    pub(crate) fn from_field(
        value: Value,
        context: &dyn Display,
    ) -> Result<Option<NonZeroU32>, ProdromeError> {
        Option::<u32>::from_field(value, context)?
            .map(|m| {
                NonZeroU32::new(m).ok_or_else(|| ProdromeError::invalid("no minutes".to_owned()))
            })
            .transpose()
    }
}
