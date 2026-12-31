use components::Pressed;

use crate::address::Number;
use crate::deck::Deck;
use crate::model::View;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Msg {
    Next,
    Back,
    /// The slide the address names. A [`Place`](crate::Place) is made from a deck, which the
    /// host's edge does not hold, so the step makes it.
    To(Number),
    /// The store's place, which it sends when it opens and at every write.
    Stored(Number),
    Show(View),
    /// A key was pressed, or a button of what can be done.
    Keys(Pressed<Msg>),
    /// The host typeset the deck.
    Opened(Deck),
    /// The host could not do or read what the deck asked, in the words that say why.
    Failed(String),
}
