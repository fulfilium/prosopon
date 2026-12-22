use std::num::NonZeroU32;

use crate::book::{Change, Entry};
use crate::recipe::{Course, Line, Recipe, Tag};

fn lines(words: &[&str]) -> Vec<Line> {
    words.iter().filter_map(|line| Line::of(line)).collect()
}

/// The invented recipes a new box starts from.
pub fn seeds() -> Vec<Change> {
    let seed = |id: &str, title, minutes, course, tags: &[Tag], ingredients, steps| {
        Line::of(title).map(|title| Change {
            id: id.to_owned(),
            entry: Entry::Put(Recipe {
                title,
                minutes: NonZeroU32::new(minutes),
                course,
                tags: tags.iter().copied().collect(),
                ingredients: lines(ingredients),
                steps: lines(steps),
            }),
        })
    };
    [
        seed(
            "porridge",
            "Pear porridge",
            15,
            Course::Main,
            &[Tag::Breakfast, Tag::Quick],
            &["80 g oats", "250 ml milk", "1 ripe pear", "A pinch of salt"],
            &[
                "Simmer the oats in the milk with the salt.",
                "Slice the pear over the top.",
            ],
        ),
        seed(
            "traybake",
            "Lemon and chickpea traybake with charred greens",
            40,
            Course::Main,
            &[Tag::Dinner],
            &[
                "1 tin of chickpeas",
                "1 lemon",
                "2 handfuls of greens",
                "Olive oil",
            ],
            &[
                "Heat the oven.",
                "Roast everything on one tray for half an hour.",
            ],
        ),
        seed(
            "fool",
            "Rhubarb fool",
            0,
            Course::Dessert,
            &[],
            &["400 g rhubarb", "3 spoons of sugar", "200 ml cream"],
            &[
                "Stew the rhubarb with the sugar and let it cool.",
                "Fold it into the cream.",
            ],
        ),
    ]
    .into_iter()
    .flatten()
    .collect()
}
