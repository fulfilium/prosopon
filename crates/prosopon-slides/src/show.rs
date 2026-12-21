use viewtree::node::{block, el};
use viewtree::{Attr, Node, Tag, view};

use crate::address::Number;
use crate::deck::Upcoming;
use crate::model::{At, Model, View};
use crate::msg::Msg;

/// The page of the deck's Typst that a number names, which the host typesets into the block.
fn page(number: Number) -> Node<Msg> {
    el(Tag::Article)
        .set(Attr::Class, "slide")
        .child(block(number.get().to_string(), "Typesetting"))
        .node()
}

impl Model {
    #[must_use]
    pub fn view(&self) -> Node<Msg> {
        match (self.at(), self.shown()) {
            (At::Opening(_), View::Remote) => {
                view! { Div "remote" [view! { P "count" ["Typesetting"] }] }
            }
            (at @ At::Opening(_), View::Audience | View::Presenter) | (at, View::Audience) => {
                audience(at.number())
            }
            (At::Open { deck, place }, View::Remote) => {
                view! { Div "remote" [
                    notes(deck.notes(*place)),
                    view! { P "count" [format!("{} of {}", place.number().get(), deck.count())] },
                    view! { Nav "bar" [
                        button("back", "Back", Msg::Back),
                        button("next", "Next", Msg::Next),
                    ] },
                ] }
            }
            (At::Open { deck, place }, View::Presenter) => {
                let upcoming = match place.after() {
                    Upcoming::Page(next) => page(next.number()),
                    Upcoming::End => view! { P "end" ["End of the deck"] },
                };
                view! { Div "presenter" [
                    view! { Section "now" [page(place.number())] },
                    notes(deck.notes(*place)),
                    view! { Section "upcoming" [view! { H2 ["Next"] }, upcoming] },
                    view! { Nav "bar" [
                        button("back", "Back", Msg::Back),
                        view! { P "count" [format!("{} of {}", place.number().get(), deck.count())] },
                        button("next", "Next", Msg::Next),
                    ] },
                ] }
            }
        }
    }
}

/// The slide, and over its two halves what a tap lands on. They are not buttons, so a tap leaves
/// no focus for the space key to press again. While the deck is typeset, the presenter sees this
/// too.
fn audience(number: Number) -> Node<Msg> {
    view! { Div "audience" [
        page(number),
        view! { Div "back" @click(Msg::Back) },
        view! { Div "next" @click(Msg::Next) },
    ] }
}

/// What the source says of the slide, one paragraph for each note.
fn notes(words: &[String]) -> Node<Msg> {
    el(Tag::Aside)
        .set(Attr::Class, "notes")
        .child(view! { H2 ["Notes"] })
        .child(
            words
                .iter()
                .map(|words| view! { P "words" [words.as_str()] })
                .collect::<Vec<_>>(),
        )
        .node()
}

/// A button the stylesheet and the tests find by its class.
fn button(class: &str, label: &str, msg: Msg) -> Node<Msg> {
    view! { Button {Attr::Type => "button", Attr::Class => class} @click(msg) [label] }
}
