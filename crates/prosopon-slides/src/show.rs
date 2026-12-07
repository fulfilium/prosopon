use viewtree::kit::{button, para};
use viewtree::node::el;
use viewtree::{Attr, Node, Tag, view};

use crate::deck::{Part, Slide, Upcoming};
use crate::model::{Model, View};
use crate::msg::Msg;

fn part(part: &Part) -> Node<Msg> {
    match part {
        Part::Title(words) => view! { H1 "title" [words.as_str()] },
        Part::Heading(words) => view! { H2 "heading" [words.as_str()] },
        Part::Words(words) => para("words", words.as_str()),
        Part::Bullets(items) => el(Tag::Ul)
            .set(Attr::Class, "bullets")
            .child(
                items
                    .iter()
                    .map(|item| view! { Li [item.as_str()] })
                    .collect::<Vec<_>>(),
            )
            .node(),
        Part::Code(source) => view! { Pre "code" [view! { Code [source.as_str()] }] },
    }
}

fn slide(slide: &Slide) -> Node<Msg> {
    el(Tag::Article)
        .set(Attr::Class, "slide")
        .child(slide.parts.iter().map(part).collect::<Vec<_>>())
        .node()
}

impl Model {
    #[must_use]
    pub fn view(&self) -> Node<Msg> {
        match self.shown() {
            View::Audience => self.audience(),
            View::Presenter => self.presenter(),
        }
    }

    /// The current slide, and over its two halves what a tap lands on. They are not buttons, so a
    /// tap leaves no focus for the space key to press again.
    fn audience(&self) -> Node<Msg> {
        view! { Div "audience" [
            slide(self.deck().slide(self.place())),
            view! { Div "back" @click(Msg::Back) },
            view! { Div "next" @click(Msg::Next) },
        ] }
    }

    fn presenter(&self) -> Node<Msg> {
        let (deck, place) = (self.deck(), self.place());
        let upcoming = match deck.after(place) {
            Upcoming::Slide(next) => slide(next),
            Upcoming::End => para("end", "End of the deck"),
        };
        view! { Div "presenter" [
            view! { Section "now" [slide(deck.slide(place))] },
            view! { Aside "notes" [
                view! { H2 ["Notes"] },
                para("words", deck.slide(place).notes.as_str()),
            ] },
            view! { Section "upcoming" [view! { H2 ["Next"] }, upcoming] },
            view! { Nav "bar" [
                button("back", "Back", Msg::Back, false),
                para("count", format!("{} of {}", place.number().get(), deck.count())),
                button("next", "Next", Msg::Next, false),
            ] },
        ] }
    }
}
