//! The laws every part obeys, as checks a part's standing test runs over its own views.

use viewtree::node::Element;
use viewtree::{Attr, Node, Painter};

use crate::choice::Choice;
use crate::component::Component;
use crate::gesture::DRIVEN;

fn elements<M>(node: &Node<M>, into: &mut Vec<ElementInfo>) {
    match node {
        Node::Element(e) => {
            into.push(ElementInfo::of(e));
            for kid in e.kids.nodes() {
                elements(kid, into);
            }
        }
        Node::Lazy(l) => elements(&l.draw(), into),
        Node::Text(..) | Node::Foreign(..) | Node::Block(..) => {}
    }
}

/// What takes a touch on a node: the gesture that drives it, a handler of the view, or a link.
#[derive(Debug)]
enum Touch {
    Gesture,
    Handler,
    Link,
}

struct ElementInfo {
    class: String,
    selected: Option<String>,
    touch: Option<Touch>,
}

impl ElementInfo {
    fn of<M>(e: &Element<M>) -> Self {
        let attr = |a: Attr| {
            e.attrs
                .iter()
                .find(|(b, _)| *b == a)
                .map(|(_, v)| v.clone())
        };
        let touch = if attr(DRIVEN).is_some() {
            Some(Touch::Gesture)
        } else if !e.on.is_empty() {
            Some(Touch::Handler)
        } else if e.tag == viewtree::Tag::A && attr(Attr::Href).is_some() {
            Some(Touch::Link)
        } else {
            None
        };
        Self {
            class: attr(Attr::Class).unwrap_or_default(),
            selected: attr(Attr::AriaSelected),
            touch,
        }
    }
}

/// Law 1: the draw is idempotent. A second view of one `(State, Lent)` diffs to no patch.
pub fn draw_is_idempotent<'a, C: Component>(state: &C::State, lent: C::Lent<'a>)
where
    C::Lent<'a>: Copy,
{
    let (mut painter, _) = Painter::start(C::view(state, lent));
    let again = painter.paint(C::view(state, lent));
    assert!(again.is_empty(), "a second view painted {again:?}");
}

/// Law 2: the events are closed. Each handler of the view yields an event that `step` takes,
/// and the answers are returned, one list for each handler, for the part's own assertions.
pub fn events_are_taken<'a, C: Component>(state: &C::State, lent: C::Lent<'a>) -> Vec<Vec<C::Out>>
where
    C::State: Clone,
    C::Ev: 'static,
    C::Lent<'a>: Copy,
{
    C::view(state, lent)
        .answers("")
        .into_iter()
        .map(|ev| C::step(&mut state.clone(), lent, ev))
        .collect()
}

/// Law 3: the thumb size. Every node a gesture drives, and everything else that takes a tap, a handler or a link,
/// carries the `tap` class, whose one rule sets `min-height: var(--tap)`.
pub fn thumb_size<M>(node: &Node<M>) {
    let mut all = Vec::new();
    elements(node, &mut all);
    for (e, touch) in all.iter().filter_map(|e| Some((e, e.touch.as_ref()?))) {
        assert!(
            e.class.split_whitespace().any(|c| c == "tap"),
            "a node taking a touch as {touch:?} has class {:?}, not `tap`",
            e.class
        );
    }
}

/// The `Required` law: when the chosen value is among the options, exactly one option is lit, and a
/// pick of it emits nothing.
pub fn required_is_lit_once<T: Clone + PartialEq>(choice: &Choice<T>, chosen: &T) {
    let view = Choice::view(&(), choice);
    let mut all = Vec::new();
    elements(&view, &mut all);
    let lit = all
        .iter()
        .filter(|e| e.selected.as_deref() == Some("true"))
        .count();
    assert_eq!(lit, 1, "{lit} options are lit");
    assert!(
        Choice::step(&mut (), choice, crate::choice::Pick(chosen.clone())).is_empty(),
        "a pick of the chosen emitted something"
    );
}
