use crate::Effect;
use crate::address::Number;
use crate::deck::{Deck, Place};
use crate::msg::Msg;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum View {
    /// The current slide, full window.
    Audience,
    /// The current slide, its notes, the next slide and where the deck stands.
    Presenter,
}

impl View {
    #[must_use]
    pub fn other(self) -> Self {
        match self {
            View::Audience => View::Presenter,
            View::Presenter => View::Audience,
        }
    }
}

/// The deck and the place in it.
#[derive(Debug, Clone)]
pub struct Model {
    deck: Deck,
    place: Place,
    view: View,
}

impl Model {
    /// A deck opened at the slide the address names, if it names one, in the audience's view.
    /// The address is written back, so a reload and a shared link open the same slide.
    #[must_use]
    pub fn start(deck: Deck, address: Option<Number>) -> (Self, Vec<Effect>) {
        let place = address.map_or_else(|| deck.first(), |n| deck.place(n));
        let model = Self {
            deck,
            place,
            view: View::Audience,
        };
        let written = model.write();
        (model, vec![written])
    }

    #[must_use]
    pub fn deck(&self) -> &Deck {
        &self.deck
    }

    #[must_use]
    pub fn place(&self) -> Place {
        self.place
    }

    #[must_use]
    pub fn shown(&self) -> View {
        self.view
    }

    /// The address holds the slide number after every step that moves the place, and after a
    /// `To` that the place does not agree with (a number past the deck's end).
    pub fn update(&mut self, msg: Msg) -> Vec<Effect> {
        let before = self.place;
        let said = match msg {
            Msg::Next => {
                self.place = self.place.next();
                before.number()
            }
            Msg::Back => {
                self.place = self.place.back();
                before.number()
            }
            Msg::To(number) => {
                self.place = self.deck.place(number);
                number
            }
            Msg::Show(view) => {
                self.view = view;
                before.number()
            }
        };
        if said == self.place.number() {
            Vec::new()
        } else {
            vec![self.write()]
        }
    }

    fn write(&self) -> Effect {
        Effect::Replace {
            href: self.place.number().href(),
        }
    }
}
