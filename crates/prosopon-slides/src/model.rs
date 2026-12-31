use crate::Effect;
use crate::address::{Address, Located, Name, Number, Sharing};
use crate::ask::{Ask, Own};
use crate::deck::{Deck, Place};
use crate::msg::Msg;
use components::Keyboard;
use prosopon::{ToastKind, Waits};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum View {
    /// The current slide, full window.
    Audience,
    /// The current slide, its notes, the next slide and where the deck stands.
    Presenter,
    /// A second device's controls: a big Next and Back, the notes and where the deck stands.
    Remote,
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
    sharing: Sharing,
    keyboard: Keyboard,
}

impl Model {
    /// The deck asks for its pages, in the view the address names, to open at the slide it
    /// names, if it names one. A deck named in the address has its place in the store.
    #[must_use]
    pub fn start(address: &Address) -> (Self, Vec<Effect>) {
        let Located { sharing, number } = address.located().unwrap_or_else(Located::first);
        let model = Self {
            at: At::Opening(number),
            view: address.view(),
            sharing,
            keyboard: Keyboard::default(),
        };
        let asked = Effect::Other(Own::Pages {
            ask: Waits::with(Ask::Pages, ()),
        });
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

    #[must_use]
    pub fn sharing(&self) -> &Sharing {
        &self.sharing
    }

    pub(crate) fn keyboard(&self) -> &Keyboard {
        &self.keyboard
    }

    /// Where the place is decided, so where it moves:
    ///
    /// - A deck with no store moves its place itself. Next, back and a number in the address
    ///   move it, and the address follows after every step that moves it, and after a `To`
    ///   that the place does not agree with (a number past the deck's end).
    /// - A deck with a store never moves its place but by the store's. Next, back and a number
    ///   in the address write the place they name to the store, and the page moves when the
    ///   store sends it, as it sends every write, back to the page that made it too. The address
    ///   follows each place the store sends. The place shown is the last the store sent, or the
    ///   address's until it sends one.
    pub fn update(&mut self, msg: Msg) -> Vec<Effect> {
        match msg {
            Msg::Show(view) => {
                self.view = view;
                Vec::new()
            }
            Msg::Keys(pressed) => match self.keyboard.heard(pressed) {
                Some(msg) => self.update(msg),
                None => Vec::new(),
            },
            Msg::Failed(words) => vec![Effect::Toast {
                words,
                kind: ToastKind::Error,
            }],
            Msg::Opened(deck) => {
                let place = deck.place(self.at.number());
                self.at = At::Open { deck, place };
                vec![write(&self.sharing, place)]
            }
            Msg::Stored(number) => match &mut self.at {
                At::Opening(wanted) => {
                    *wanted = number;
                    Vec::new()
                }
                At::Open { deck, place } => {
                    *place = deck.place(number);
                    vec![write(&self.sharing, *place)]
                }
            },
            Msg::To(number) => match (&mut self.at, &self.sharing) {
                (At::Opening(wanted), Sharing::Alone) => {
                    *wanted = number;
                    Vec::new()
                }
                (At::Opening(_), Sharing::With(_)) => Vec::new(),
                (At::Open { deck, place }, Sharing::Alone) => {
                    *place = deck.place(number);
                    written(&Sharing::Alone, number, *place)
                }
                (At::Open { deck, .. }, Sharing::With(name)) => vec![put(name, deck.place(number))],
            },
            Msg::Next => self.moved(Place::next),
            Msg::Back => self.moved(Place::back),
        }
    }

    fn moved(&mut self, by: fn(Place) -> Place) -> Vec<Effect> {
        match (&mut self.at, &self.sharing) {
            (At::Opening(_), Sharing::Alone | Sharing::With(_)) => Vec::new(),
            (At::Open { place, .. }, Sharing::Alone) => {
                let was = place.number();
                *place = by(*place);
                written(&Sharing::Alone, was, *place)
            }
            (At::Open { place, .. }, Sharing::With(name)) => vec![put(name, by(*place))],
        }
    }
}

fn written(sharing: &Sharing, said: Number, place: Place) -> Vec<Effect> {
    if said == place.number() {
        Vec::new()
    } else {
        vec![write(sharing, place)]
    }
}

fn write(sharing: &Sharing, place: Place) -> Effect {
    Effect::Replace {
        href: sharing.href(place.number()),
    }
}

fn put(name: &Name, place: Place) -> Effect {
    Effect::Post {
        ask: Ask::Said,
        path: name.place(),
        body: place.number(),
    }
}
