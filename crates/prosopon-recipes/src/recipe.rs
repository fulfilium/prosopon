//! A recipe, and the words of the form it is written in.

use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU32;

use components::Title;
use prodrome::literal::codec::Literal;

/// One of a few words that a recipe is filed under.
pub trait Named: Copy + Ord + Sized + 'static {
    const ALL: &'static [Self];
    fn word(self) -> &'static str;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Tag {
    Breakfast,
    Dinner,
    Quick,
}

impl Named for Tag {
    const ALL: &'static [Self] = &[Self::Breakfast, Self::Dinner, Self::Quick];
    fn word(self) -> &'static str {
        match self {
            Self::Breakfast => "Breakfast",
            Self::Dinner => "Dinner",
            Self::Quick => "Quick",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Course {
    Starter,
    Main,
    Dessert,
}

impl Named for Course {
    const ALL: &'static [Self] = &[Self::Starter, Self::Main, Self::Dessert];
    fn word(self) -> &'static str {
        match self {
            Self::Starter => "Starter",
            Self::Main => "Main",
            Self::Dessert => "Dessert",
        }
    }
}

/// Words with something in them, without the space around them.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Line(String);

impl Line {
    pub fn of(words: &str) -> Option<Self> {
        let words = words.trim();
        (!words.is_empty()).then(|| Self(words.to_owned()))
    }

    pub fn words(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Literal)]
pub struct Recipe {
    pub title: Line,
    #[literal(with = prosopon_store::records::not_zero)]
    pub minutes: Option<NonZeroU32>,
    pub course: Course,
    pub tags: BTreeSet<Tag>,
    pub ingredients: Vec<Line>,
    pub steps: Vec<Line>,
}

impl Recipe {
    /// The title over the time and the tags.
    pub fn head(&self) -> Title {
        let time = self.minutes.map(|m| format!("{m} min"));
        let tags = self.tags.iter().map(|tag| tag.word().to_owned());
        Title::new(self.title.words()).facts(time.into_iter().chain(tags))
    }

    /// Whether the title holds `search` and the recipe has every tag in `lit`.
    pub fn matches(&self, search: &str, lit: &BTreeSet<Tag>) -> bool {
        let search = search.trim().to_lowercase();
        lit.is_subset(&self.tags) && self.title.words().to_lowercase().contains(&search)
    }

    /// The whole recipe as words to send to somebody.
    pub fn text(&self) -> String {
        let lines = |all: &[Line]| all.iter().map(Line::words).collect::<Vec<_>>().join("\n");
        format!(
            "{}\n\n{}\n\n{}",
            self.title.words(),
            lines(&self.ingredients),
            lines(&self.steps)
        )
    }
}

/// The form of a recipe, each field as it stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Draft {
    pub title: String,
    pub time: String,
    pub course: Course,
    pub tags: BTreeSet<Tag>,
    /// Each row under a number it keeps while other rows come and go.
    pub ingredients: BTreeMap<u32, String>,
    pub steps: Vec<Line>,
}

/// Why a draft is not yet a recipe.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unfit {
    Untitled,
    Time,
}

impl Unfit {
    pub fn words(self) -> &'static str {
        match self {
            Self::Untitled => "Give it a title first",
            Self::Time => "Time is a whole number of minutes",
        }
    }
}

impl Draft {
    pub fn blank() -> Self {
        Self {
            title: String::new(),
            time: String::new(),
            course: Course::Main,
            tags: BTreeSet::new(),
            ingredients: BTreeMap::from([(0, String::new())]),
            steps: Vec::new(),
        }
    }

    pub fn of(recipe: &Recipe) -> Self {
        Self {
            title: recipe.title.words().to_owned(),
            time: recipe.minutes.map_or_else(String::new, |m| m.to_string()),
            course: recipe.course,
            tags: recipe.tags.clone(),
            ingredients: (0..)
                .zip(recipe.ingredients.iter().map(|i| i.words().to_owned()))
                .collect(),
            steps: recipe.steps.clone(),
        }
    }

    pub fn another_row(&mut self) {
        let next = self.ingredients.keys().next_back().map_or(0, |n| n + 1);
        self.ingredients.insert(next, String::new());
    }

    /// The time the form says, when it says one.
    pub fn minutes(&self) -> Result<Option<NonZeroU32>, Unfit> {
        Line::of(&self.time)
            .map(|time| time.words().parse().map_err(|_| Unfit::Time))
            .transpose()
    }

    /// The recipe the form says. A blank ingredient row says nothing.
    pub fn recipe(&self) -> Result<Recipe, Unfit> {
        let title = Line::of(&self.title).ok_or(Unfit::Untitled)?;
        Ok(Recipe {
            title,
            minutes: self.minutes()?,
            course: self.course,
            tags: self.tags.clone(),
            ingredients: self
                .ingredients
                .values()
                .filter_map(|i| Line::of(i))
                .collect(),
            steps: self.steps.clone(),
        })
    }
}
