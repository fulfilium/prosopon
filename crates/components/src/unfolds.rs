use partnames::node::{Child, Never, el};
use partnames::{Attr, Node, Tag, view};

use crate::button::button;
use crate::catalogue::Catalogued;
use crate::checkbox::{Tick, checkbox};
use crate::disclosure::{Disclosure, Fold};
use crate::go::Go;
use crate::layout::{Layout, rows};
use crate::title::Time;

/// A [`Disclosure`] whose header is a title over its facts, with controls that a press on the title leaves alone.
/// [`Unfolds::draw`] draws it.
#[derive(Debug, Clone)]
pub struct Unfolds<A> {
    opening: Disclosure,
    lead: Option<Node<A>>,
    when: Option<Time>,
    facts: Layout<A>,
    foot: Vec<Node<A>>,
}

/// An item of a list that opens in place. Shut, its title ends after three lines; open, it is whole. The page holds the
/// `Fold`, and gives the title's button its own attributes with [`Disclosure::with_button`].
///
/// ```
/// use components::{Disclosure, Fold, Tick, checkbox, unfolds};
/// let task = unfolds(Disclosure::new("Water the plants", Fold::Shut, "plants"))
///     .lead(checkbox("Done: Water the plants", Tick::Off, "done"))
///     .when("Due Friday")
///     .draw("flip", Vec::new);
/// ```
#[must_use]
pub fn unfolds<A>(opening: Disclosure) -> Unfolds<A> {
    Unfolds {
        opening,
        lead: None,
        when: None,
        facts: Layout::empty(),
        foot: Vec::new(),
    }
}

impl<A: 'static> Unfolds<A> {
    /// The control at the leading edge. Of a checkbox only the box is seen, so its label names what it ticks:
    /// "Done: Water the plants".
    #[must_use]
    pub fn lead(mut self, control: Node<A>) -> Self {
        self.lead = Some(control);
        self
    }

    /// When it is or was, on the first line under the title.
    #[must_use]
    pub fn when(mut self, when: impl Into<Time>) -> Self {
        self.when = Some(when.into());
        self
    }

    /// One more line under the title: words, or a drawn node, which answers nothing because a press on it is the title's.
    /// A link in it is followed.
    #[must_use]
    pub fn fact(mut self, key: &str, line: impl Child<Never>) -> Self {
        self.facts = self.facts.with(format!("fact:{key}"), under(line));
        self
    }

    /// Controls under the facts, which stand while the body is shut too.
    #[must_use]
    pub fn foot(mut self, controls: Vec<Node<A>>) -> Self {
        self.foot = controls;
        self
    }

    /// Drawn as an item of a list. A press on the title or on a fact is `flip`; `body` fills the region under them.
    #[must_use]
    pub fn draw(self, flip: A, body: impl FnOnce() -> Vec<Node<A>>) -> Node<A> {
        let words = el(Tag::Span)
            .set(Attr::Class, "unfolds-words")
            .child(self.opening.header().nodes())
            .node();
        let title = self
            .opening
            .button("tap unfolds-title", flip)
            .child(words)
            .node();
        let head = Layout::empty()
            .with("title", title)
            .with("when", self.when.map(|when| under(when.node())))
            .then(self.facts);
        let foot = (!self.foot.is_empty()).then_some(self.foot);
        let parts = Layout::empty()
            .with("lead", self.lead.map(|c| view! { Div "unfolds-lead" [c] }))
            .with(
                "head",
                el(Tag::Div)
                    .set(Attr::Class, "unfolds-head")
                    .named(head)
                    .node(),
            )
            .with("foot", foot.map(|c| view! { Div "unfolds-foot" [c] }))
            .with("body", self.opening.region("unfolds-body", body));
        el(Tag::Div).set(Attr::Class, "unfolds").named(parts).node()
    }
}

/// A line under the title.
fn under<A: 'static>(line: impl Child<Never>) -> Node<A> {
    el(Tag::Div)
        .set(Attr::Class, "unfolds-fact")
        .child(line)
        .node()
        .map(|never| match never {})
}

/// An item that opens, in each of its states, over a second one that shows what the opening moves.
#[must_use]
pub(crate) fn catalogue() -> Vec<Catalogued> {
    const LONG: &str = "Lemon and chickpea traybake with charred greens, a herb dressing and the flatbreads from the \
                        freezer, for six people, with enough left over for two lunches later in the week";
    let titled = |title: &str, fold| {
        unfolds::<()>(Disclosure::new(title, fold, "unfolds-body")).when("Due Friday")
    };
    let done = |title: &str| checkbox(format!("Done: {title}"), Tick::Off, ());
    let task = |title: &str, fold| titled(title, fold).lead(done(title));
    let drawn = |item: Unfolds<()>| {
        let next = "Sweep the stairs";
        let next = unfolds(Disclosure::new(next, Fold::Shut, "unfolds-next")).lead(done(next));
        let body = || vec![view! { P ["Two cans for the ferns, one for the rest."] }];
        rows([
            ("item", item.draw((), body)),
            ("next", next.draw((), Vec::new)),
        ])
        .into()
    };
    let water = "Water the plants";
    let answered = |fold| {
        let later = button("Not today", Go::Act(()));
        task(water, fold).foot(vec![later])
    };
    crate::catalogue::states(
        "unfolds",
        [
            ("without a control", drawn(titled(water, Fold::Shut))),
            (
                "with a control and facts",
                drawn(task(water, Fold::Shut).fact("why", "The balcony is dry")),
            ),
            ("open", drawn(task(water, Fold::Open))),
            ("a long title, shut", drawn(task(LONG, Fold::Shut))),
            ("a long title, open", drawn(task(LONG, Fold::Open))),
            ("with controls at its foot", drawn(answered(Fold::Shut))),
            (
                "with controls at its foot, open",
                drawn(answered(Fold::Open)),
            ),
        ],
    )
}
