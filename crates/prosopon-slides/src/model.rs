use crate::Effect;
use crate::address::{Address, Number};
use crate::ask::Ask;
use crate::deck::{Deck, Place};
use crate::msg::Msg;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum View {
    /// The current slide, full window.
    Audience,
    /// The current slide, its notes, the next slide and where the deck stands.
    Presenter,
    /// A second device's controls: a big Next and Back, the notes and where the deck stands.
    Remote,
}

impl View {
    /// The view `p` goes to. The remote is what a device is for, not a view to leave by a key.
    #[must_use]
    pub fn other(self) -> Self {
        match self {
            View::Audience => View::Presenter,
            View::Presenter => View::Audience,
            View::Remote => View::Remote,
        }
    }
}

/// Where the deck stands: its pages are being typeset and the address names the slide to open
/// at, or they are typeset and the place is in them.
#[derive(Debug, Clone)]
pub enum At {
    Opening(Number),
    Open { deck: Deck, place: Place },
}

impl At {
    /// The slide shown, or to be shown once the deck is typeset.
    #[must_use]
    pub fn number(&self) -> Number {
        match self {
            At::Opening(wanted) => *wanted,
            At::Open { place, .. } => place.number(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Model {
    at: At,
    view: View,
}

impl Model {
    /// The deck asks for its pages, in the view the address names, to open at the slide it
    /// names, if it names one.
    #[must_use]
    pub fn start(address: &Address) -> (Self, Vec<Effect>) {
        let model = Self {
            at: At::Opening(address.number().unwrap_or(Number::FIRST)),
            view: address.view(),
        };
        let asked = Effect::Get {
            ask: Ask::Pages,
            path: Ask::PATH.to_owned(),
        };
        (model, vec![asked])
    }

    #[must_use]
    pub fn at(&self) -> &At {
        &self.at
    }

    #[must_use]
    pub fn shown(&self) -> View {
        self.view
    }

    /// The address holds the slide number once the deck opens (so a reload and a shared link
    /// open the same slide), after every step that moves the place, and after a `To` that the
    /// place does not agree with (a number past the deck's end).
    pub fn update(&mut self, msg: Msg) -> Vec<Effect> {
        match msg {
            Msg::Show(view) => {
                self.view = view;
                Vec::new()
            }
            Msg::Unread(words) => vec![Effect::Toast { words }],
            Msg::Opened(deck) => {
                let place = deck.place(self.at.number());
                self.at = At::Open { deck, place };
                vec![write(place)]
            }
            Msg::To(number) => match &mut self.at {
                At::Opening(wanted) => {
                    *wanted = number;
                    Vec::new()
                }
                At::Open { deck, place } => {
                    *place = deck.place(number);
                    written(number, *place)
                }
            },
            Msg::Next => self.moved(Place::next),
            Msg::Back => self.moved(Place::back),
        }
    }

    fn moved(&mut self, by: fn(Place) -> Place) -> Vec<Effect> {
        match &mut self.at {
            At::Opening(_) => Vec::new(),
            At::Open { place, .. } => {
                let was = place.number();
                *place = by(*place);
                written(was, *place)
            }
        }
    }
}

fn written(said: Number, place: Place) -> Vec<Effect> {
    if said == place.number() {
        Vec::new()
    } else {
        vec![write(place)]
    }
}

fn write(place: Place) -> Effect {
    Effect::Replace {
        href: place.number().href(),
    }
}
