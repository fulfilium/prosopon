use partnames::Attr::{Class, Href, Type};
use partnames::node::{Handler, Listener, el};
use partnames::{Moment, Node, Tag, When};

/// What a tap does. It tells the page something, with the instant of the press or without, or goes to a place in the
/// address.
#[derive(Debug, Clone)]
pub enum Go<A> {
    Act(A),
    Press(When, Handler<Moment, A>),
    Link(String),
}

impl<A: PartialEq> PartialEq for Go<A> {
    fn eq(&self, other: &Go<A>) -> bool {
        match (self, other) {
            (Go::Act(a), Go::Act(b)) => a == b,
            (Go::Press(a, f), Go::Press(b, g)) => a == b && f == g,
            (Go::Link(a), Go::Link(b)) => a == b,
            (Go::Act(_) | Go::Press(..) | Go::Link(_), _) => false,
        }
    }
}

impl<A: Eq> Eq for Go<A> {}

impl<A: Clone + 'static> Go<A> {
    /// A button that sends the act, or a link to the place; `mark` adds what the caller's part says of it. With
    /// `None` it is a button that does nothing.
    pub(crate) fn tap(
        go: Option<Go<A>>,
        class: &str,
        kids: Vec<Node<A>>,
        mark: impl FnOnce(partnames::node::El<A>, Option<&Go<A>>) -> partnames::node::El<A>,
    ) -> Node<A> {
        let button = |class: &str| el(Tag::Button).set(Class, class).set(Type, "button");
        match go {
            Some(Go::Link(to)) => mark(
                el(Tag::A).set(Class, class).set(Href, to.as_str()),
                Some(&Go::Link(to)),
            )
            .child(kids)
            .node(),
            Some(Go::Act(act)) => {
                let go = Go::Act(act.clone());
                mark(button(class), Some(&go)).click(act).child(kids).node()
            }
            Some(Go::Press(when, f)) => {
                let go = Go::Press(when, f.clone());
                mark(button(class), Some(&go))
                    .on(Listener::Press(when, f))
                    .child(kids)
                    .node()
            }
            None => mark(button(class), None).child(kids).node(),
        }
    }
}
