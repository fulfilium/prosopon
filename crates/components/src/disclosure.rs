use clocked::{Machine, Part, Readout, Reset, Tick};
use viewtree::Attr::{AriaControls, AriaExpanded, Class, Id, Type};
use viewtree::node::el;
use viewtree::{Node, Tag};

use crate::component::Component;
use crate::gesture::Events;
use crate::label::Label;
use crate::toggle::Press;

/// Whether a fold shows its body.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fold {
    Shut,
    Open,
}

impl Fold {
    #[must_use]
    pub fn flip(self) -> Self {
        match self {
            Fold::Shut => Fold::Open,
            Fold::Open => Fold::Shut,
        }
    }

    pub(crate) fn aria(self) -> &'static str {
        match self {
            Fold::Shut => "false",
            Fold::Open => "true",
        }
    }
}

/// A fold is a part, so a page keeps its folds as one `Keyed<FoldKey, Fold, ..>`: a press flips the fold it names,
/// and `reconcile` drops the folds whose key has gone. It is lent nothing and answers the state it flipped to.
impl Machine for Fold {
    type Clock = Events;
    type In<'t> = ((), Press);
    type Out = Fold;

    fn step(&mut self, _: Tick<Events>, ((), Press): ((), Press)) -> Fold {
        *self = self.flip();
        *self
    }
}

impl Readout for Fold {
    type Reading = Fold;
    fn reading(&self) -> Fold {
        *self
    }
}

impl Reset for Fold {
    fn reset(&mut self) {
        *self = Fold::Shut;
    }
}

impl Part for Fold {
    type Lent<'t> = ();
    type Ev = Press;
}

/// A header that opens and shuts a body. The page holds the `Fold` and flips it on a `Press`; the part holds nothing.
/// `body_id` is the id of the region that holds the body, which the header names in `aria-controls`.
#[derive(Debug, Clone)]
pub struct Disclosure {
    label: Label,
    fold: Fold,
    body_id: String,
}

impl Disclosure {
    #[must_use]
    pub fn new(label: impl Into<Label>, fold: Fold, body_id: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            fold,
            body_id: body_id.into(),
        }
    }

    /// The header, and when the fold is open the region holding `body`, which the caller's nodes fill and which is
    /// not built at all while shut. A press on the header is `flip`, the caller's own message for it.
    #[must_use]
    pub fn drawn<M>(&self, flip: M, body: impl FnOnce() -> Vec<Node<M>>) -> Node<M> {
        let header = el(Tag::Button)
            .set(Class, "tap fold")
            .set(Type, "button")
            .set(AriaExpanded, self.fold.aria())
            .set(AriaControls, self.body_id.as_str())
            .click(flip)
            .child(self.label.nodes())
            .child(el(Tag::Span).set(Class, "chevron").node())
            .node();
        let region = match self.fold {
            Fold::Shut => None,
            Fold::Open => Some(
                el(Tag::Div)
                    .set(Id, self.body_id.as_str())
                    .set(Class, "fold-body")
                    .child(body())
                    .node(),
            ),
        };
        el(Tag::Div)
            .set(Class, "disclosure")
            .child(header)
            .child(region)
            .node()
    }
}

impl Component for Disclosure {
    type Lent<'a> = &'a Disclosure;
    type State = ();
    type Ev = Press;
    type Out = Press;

    fn step((): &mut (), _: &Disclosure, Press: Press) -> Vec<Press> {
        vec![Press]
    }

    /// With no body: a page that has one draws with `drawn`.
    fn view((): &(), lent: &Disclosure) -> Node<Press> {
        lent.drawn(Press, Vec::new)
    }
}
