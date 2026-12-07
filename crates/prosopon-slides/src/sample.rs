//! The deck that presents Prosopon, the first thing the page shows.

use crate::deck::{Deck, Part, Slide};

fn slide(parts: Vec<Part>, notes: &str) -> Slide {
    Slide {
        parts,
        notes: notes.to_owned(),
    }
}

fn heading(words: &str) -> Part {
    Part::Heading(words.to_owned())
}

fn words(words: &str) -> Part {
    Part::Words(words.to_owned())
}

fn bullets(items: &[&str]) -> Part {
    Part::Bullets(items.iter().map(|&item| item.to_owned()).collect())
}

fn code(source: &str) -> Part {
    Part::Code(source.to_owned())
}

#[must_use]
pub fn deck() -> Deck {
    Deck::new(
        slide(
            vec![
                Part::Title("Prosopon".to_owned()),
                words("A page is a model, a step and a view."),
            ],
            "This deck is a Prosopon page. Everything it does, the framework's host does for it.",
        ),
        vec![
            slide(
                vec![
                    heading("What a page is"),
                    bullets(&[
                        "A model: what the page knows",
                        "A step: what a message does to it",
                        "A view: what the model looks like",
                    ]),
                ],
                "Three things and nothing else. No component state, no lifecycle.",
            ),
            slide(
                vec![
                    heading("The model"),
                    code("struct Model {\n    deck: Deck,\n    place: Place,\n    view: View,\n}"),
                    words("This deck's whole state."),
                ],
                "The place carries its deck's last index, so it cannot name a slide the deck lacks.",
            ),
            slide(
                vec![
                    heading("The step"),
                    code("fn update(&mut self, msg: Msg) -> Vec<Effect>"),
                    words("Pure: a message in, a new model and effects out."),
                ],
                "Next, back, go to a number, show a view. Four messages. The tests run the step with no browser.",
            ),
            slide(
                vec![
                    heading("The view"),
                    words("A tree of elements and text, a function of the model alone."),
                    bullets(&[
                        "The painter keeps the previous tree",
                        "Only the difference reaches the page",
                    ]),
                ],
                "Press p to see the presenter's view: the same model, drawn another way.",
            ),
            slide(
                vec![
                    heading("Effects"),
                    words("A step never touches the world. It returns data."),
                    code("Effect::Replace { href: \"#6\".into() }"),
                    words("This deck's only effect: it writes the slide into the address."),
                ],
                "Reload the page, or send the link: the same slide opens.",
            ),
            slide(
                vec![
                    heading("The host"),
                    bullets(&[
                        "Paints the view and runs the effects",
                        "Listens to the sources the model names: here, the keys",
                        "Holds no page of its own",
                    ]),
                ],
                "A small TypeScript program. The deck's keys and its address are the page's own few lines.",
            ),
            slide(
                vec![
                    heading("Try it"),
                    bullets(&[
                        "Right, space, page down: next",
                        "Left, page up: back",
                        "p: the presenter's view",
                        "Tap the right half: next. The left half: back",
                    ]),
                ],
                "That is the end of the deck. Back goes on working.",
            ),
        ],
    )
}
