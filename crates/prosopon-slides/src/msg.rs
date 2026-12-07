use crate::address::Number;
use crate::model::View;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Msg {
    Next,
    Back,
    /// The slide the address names. A [`Place`](crate::Place) is made from a deck, which the
    /// host's edge does not hold, so the step makes it.
    To(Number),
    Show(View),
}
