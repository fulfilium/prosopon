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
    Show(View),
    /// The host typeset the deck.
    Opened(Deck),
    /// The host's answer could not be read, in the words that say why.
    Unread(String),
}
