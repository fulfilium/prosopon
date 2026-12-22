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
