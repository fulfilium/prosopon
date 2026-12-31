use components::{Can, Keys, Offers, Verb, offers};
use viewtree::Stroke;

use crate::deck::Upcoming;
use crate::model::{At, Model, View};
use crate::msg::Msg;

/// The keys of a page turner, which sends the arrows or the page keys, and the space bar.
pub const NEXT: Verb = Verb::new(
    "Next slide",
    &[Stroke::Right, Stroke::Char(' '), Stroke::PageDown],
)
.repeating();
pub const PREVIOUS: Verb = Verb::new("Previous slide", &[Stroke::Left, Stroke::PageUp]).repeating();
pub const NOTES: Verb = Verb::new("Notes and next slide", &[Stroke::Char('p')]);
pub const ALONE: Verb = Verb::new("Slide alone", &[Stroke::Char('p')]);

impl Model {
    fn offers(&self) -> Offers<Msg> {
        let unset = || Can::not("The slides are not typeset yet");
        let (next, previous) = match self.at() {
            At::Opening(_) => (unset(), unset()),
            At::Open { place, .. } => (
                match place.after() {
                    Upcoming::Page(_) => Can::now(Msg::Next),
                    Upcoming::End => Can::not("This is the last slide"),
                },
                match place.index() {
                    0 => Can::not("This is the first slide"),
                    _ => Can::now(Msg::Back),
                },
            ),
        };
        let moves = offers![NEXT => next, PREVIOUS => previous];
        match self.shown() {
            View::Audience => moves.then(offers![NOTES => Can::now(Msg::Show(View::Presenter))]),
            View::Presenter => moves.then(offers![ALONE => Can::now(Msg::Show(View::Audience))]),
            View::Remote => moves,
        }
    }

    pub(crate) fn keys(&self) -> Keys<Msg> {
        self.keyboard().over(self.offers(), Msg::Keys)
    }
}
