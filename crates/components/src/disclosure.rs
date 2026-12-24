use crate::catalogue::Catalogued;
use clocked::{Machine, Part, Readout, Reset, Tick};
use viewtree::Attr::{self, AriaControls, AriaExpanded, AriaLabel, Class, Id, Type};
use viewtree::node::{El, Never, el};
use viewtree::{Node, Tag};

use crate::gesture::Events;
use crate::label::Label;

/// Whether a fold shows its body.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fold {
    Shut,
    Open,
}

impl Fold {
    /// `Open` for a saved open flag, `Shut` for a saved shut one.
    #[must_use]
    pub fn of_open(open: bool) -> Self {
        if open { Fold::Open } else { Fold::Shut }
    }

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

/// What a disclosure's header shows. Words are named by what they say. Drawn nodes are named by `name`, which a screen
/// reader says in their place: a chart, an icon, a typeset title, or a symbol-only header such as a "…" named "More".
/// The nodes sit inside the header button, so they hold no handler that can fire.
#[derive(Debug, Clone)]
pub enum Header {
    Words(Label),
    Drawn {
        name: String,
        nodes: Vec<Node<Never>>,
    },
}

impl Header {
    #[must_use]
    pub fn drawn(name: impl Into<String>, nodes: Vec<Node<Never>>) -> Self {
        Header::Drawn {
            name: name.into(),
            nodes,
        }
    }

    pub(crate) fn nodes<M: 'static>(&self) -> Vec<Node<M>> {
        match self {
            Header::Words(label) => label.nodes(),
            Header::Drawn { nodes, .. } => nodes
                .iter()
                .map(|node| node.clone().map(|never| match never {}))
                .collect(),
        }
    }

    /// What a screen reader says in place of the nodes; words are their own name.
    fn name(&self) -> Option<&str> {
        match self {
            Header::Words(_) => None,
            Header::Drawn { name, .. } => Some(name),
        }
    }
}

impl<L: Into<Label>> From<L> for Header {
    fn from(label: L) -> Self {
        Header::Words(label.into())
    }
}

/// A press on a disclosure's header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Press;

/// A header that opens and shuts a body. The page holds the `Fold` and flips it on a `Press`; the part holds nothing.
/// `body_id` is the id of the region that holds the body, which the header names in `aria-controls`.
#[derive(Debug, Clone)]
pub struct Disclosure {
    header: Header,
    fold: Fold,
    body_id: String,
    button: Vec<(Attr, String)>,
}

impl Disclosure {
    #[must_use]
    pub fn new(header: impl Into<Header>, fold: Fold, body_id: impl Into<String>) -> Self {
        Self {
            header: header.into(),
            fold,
            body_id: body_id.into(),
            button: Vec::new(),
        }
    }

    /// Puts `attrs` on the header button, for a page that finds the button by `data-key` or `data-field`. The button's
    /// own `class`, `type`, `aria-expanded`, `aria-controls` and `aria-label` stay as the disclosure sets them.
    #[must_use]
    pub fn with_button(mut self, attrs: impl IntoIterator<Item = (Attr, String)>) -> Self {
        self.button = attrs.into_iter().collect();
        self
    }

    pub(crate) fn fold(&self) -> Fold {
        self.fold
    }

    pub(crate) fn header(&self) -> &Header {
        &self.header
    }

    /// The button that names the region it opens. A layout puts the header's nodes in it, where it wants them.
    pub(crate) fn button<M: 'static>(&self, class: &'static str, flip: M) -> El<M> {
        self.button
            .iter()
            .fold(el(Tag::Button), |button, (a, v)| button.set(*a, v.as_str()))
            .set(Class, class)
            .set(Type, "button")
            .set(AriaExpanded, self.fold.aria())
            .set(AriaControls, self.body_id.as_str())
            .set(AriaLabel, self.header.name())
            .click(flip)
    }

    /// The region the button names, holding `body`, which is not built while the fold is shut.
    pub(crate) fn region<M: 'static>(
        &self,
        class: &'static str,
        body: impl FnOnce() -> Vec<Node<M>>,
    ) -> Option<Node<M>> {
        match self.fold {
            Fold::Shut => None,
            Fold::Open => Some(
                el(Tag::Div)
                    .set(Id, self.body_id.as_str())
                    .set(Class, class)
                    .child(body())
                    .node(),
            ),
        }
    }

    /// The header, and when the fold is open the region holding `body`, which the caller's nodes fill and which is
    /// not built at all while shut. A press on the header is `flip`, the caller's own message for it. The wrapper has
    /// the class `disclosure` and then `class`, which may be empty.
    #[must_use]
    pub fn drawn<M: 'static>(
        &self,
        class: &str,
        flip: M,
        body: impl FnOnce() -> Vec<Node<M>>,
    ) -> Node<M> {
        let header = self
            .button("tap fold", flip)
            .child(self.header.nodes())
            .child(el(Tag::Span).set(Class, "chevron").node())
            .node();
        el(Tag::Div)
            .set(Class, format!("disclosure {class}").trim_end())
            .child(header)
            .child(self.region("fold-body", body))
            .node()
    }
}

/// The disclosure shut and open, with words and with a drawn header.
#[must_use]
pub(crate) fn catalogue() -> Vec<Catalogued> {
    let words = |fold, id| Disclosure::new("Details", fold, id);
    let body = || vec![crate::label("Three items, none late.")];
    let drawn = Disclosure::new(
        Header::drawn("More", vec![crate::label("More about Ada")]),
        Fold::Shut,
        "more-body",
    );
    crate::catalogue::states(
        "disclosure",
        [
            ("shut", words(Fold::Shut, "shut-body").drawn("", (), body)),
            ("open", words(Fold::Open, "open-body").drawn("", (), body)),
            ("drawn header", drawn.drawn("", (), body)),
        ],
    )
}
