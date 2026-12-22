//! The box as a store keeps it: each write puts a recipe under a name or takes the name's recipe out, and the box is
//! the writes in their order.

use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU32;

use prodrome::event::{Actor, canonical};
use prodrome::fold::sole::{One, Only, Whole};
use prodrome::literal::codec::{self, Constructor, Fields, Literal};
use prodrome::literal::{Datetime, ProdromeError, Value};
use prodrome::schema::Schema;
use prodrome::schema::headed::{Body, Event};
use prodrome_wasm_exports::Replica;
use prosopon_store::shelf::{Folded, Recorded};
use viewtree::state::{Part, Writers};

use crate::recipe::{Line, Named, Recipe, Tag};

/// What one write says of a recipe's name.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Entry {
    Put(Recipe),
    Remove,
}

const PUT: Constructor = (
    "Put",
    &[
        "recipe",
        "at",
        "actor",
        "title",
        "minutes",
        "course",
        "tags",
        "ingredients",
        "steps",
    ],
);
const REMOVE: Constructor = ("Removed", &["recipe", "at", "actor"]);

impl Body for Entry {
    type Key = String;
    type Register = Only;
    type Registers<'a> = One<'a, Whole<Event<Entry>>>;
    type Refusal = std::convert::Infallible;

    const NAME: &'static str = "Recipe";
    const EVENTS: &'static [Constructor] = &[PUT, REMOVE];

    fn writes(&self) -> impl Iterator<Item = Only> {
        Some(Only).into_iter()
    }

    fn fields(&self) -> (Constructor, Vec<Value>) {
        match self {
            Self::Put(recipe) => {
                let words = |lines: &[Line]| {
                    lines
                        .iter()
                        .map(|l| l.words().to_owned())
                        .collect::<Vec<_>>()
                };
                let tags: Vec<String> = recipe.tags.iter().map(|t| t.word().to_owned()).collect();
                (
                    PUT,
                    vec![
                        recipe.title.words().to_owned().to_value(),
                        recipe.minutes.map(NonZeroU32::get).to_value(),
                        recipe.course.word().to_owned().to_value(),
                        tags.to_value(),
                        words(&recipe.ingredients).to_value(),
                        words(&recipe.steps).to_value(),
                    ],
                )
            }
            Self::Remove => (REMOVE, Vec::new()),
        }
    }

    fn parse(fields: &mut Fields) -> Result<Event<Self>, ProdromeError> {
        let entry = match fields.name() {
            "Put" => Self::Put(recipe(fields)?),
            "Removed" => Self::Remove,
            other => return Err(codec::no_arm(Self::NAME, other)),
        };
        let Ok(event) = Event::new(
            fields.get("recipe")?,
            fields.get("at")?,
            fields.get("actor")?,
            entry,
        );
        Ok(event)
    }
}

fn recipe(fields: &mut Fields) -> Result<Recipe, ProdromeError> {
    let line = |words: String| {
        Line::of(&words).ok_or_else(|| ProdromeError::invalid("a blank line".to_owned()))
    };
    let lines = |all: Vec<String>| all.into_iter().map(line).collect::<Result<Vec<_>, _>>();
    let minutes: Option<u32> = fields.get("minutes")?;
    Ok(Recipe {
        title: line(fields.get("title")?)?,
        minutes: minutes
            .map(|m| {
                NonZeroU32::new(m).ok_or_else(|| ProdromeError::invalid("no minutes".to_owned()))
            })
            .transpose()?,
        course: named(&fields.get::<String>("course")?)?,
        tags: fields
            .get::<Vec<String>>("tags")?
            .iter()
            .map(|word| named::<Tag>(word))
            .collect::<Result<BTreeSet<_>, _>>()?,
        ingredients: lines(fields.get("ingredients")?)?,
        steps: lines(fields.get("steps")?)?,
    })
}

fn named<T: Named>(word: &str) -> Result<T, ProdromeError> {
    T::named(word).ok_or_else(|| ProdromeError::invalid(format!("no such word: {word}")))
}

/// One write of the box.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Change {
    pub id: String,
    pub entry: Entry,
}

/// The recipes by name: the shared part of the page.
pub struct Book;

impl Part for Book {
    type Value = BTreeMap<String, Recipe>;
    type Event = Change;
    type Key = String;
    const WRITERS: Writers = Writers::MultiValue;

    fn apply(value: &mut Self::Value, change: &Change) {
        match &change.entry {
            Entry::Put(recipe) => {
                value.insert(change.id.clone(), recipe.clone());
            }
            Entry::Remove => {
                value.remove(&change.id);
            }
        }
    }

    fn key(change: &Change) -> String {
        change.id.clone()
    }
}

impl Recorded for Book {
    type Kind = Event<Entry>;

    fn vocabulary() -> Result<<Event<Entry> as Schema>::Vocabulary, String> {
        Ok(<<Event<Entry> as Schema>::Vocabulary as Default>::default())
    }

    fn print(change: &Change, at: Datetime, actor: &str) -> Result<String, String> {
        let actor = Actor::new(actor).map_err(|refused| refused.to_string())?;
        let Ok(event) = Event::new(change.id.clone(), at, actor, change.entry.clone());
        Ok(canonical(&event))
    }
}

impl Folded<Book> for Book {
    fn read(replica: &Replica<Event<Entry>>) -> Result<Self::Value, String> {
        let read = replica.read().map_err(|refusal| refusal.clone())?;
        let mut value = BTreeMap::new();
        for event in read.events() {
            let change = Change {
                id: event.key().clone(),
                entry: event.body().clone(),
            };
            Self::apply(&mut value, &change);
        }
        Ok(value)
    }
}
