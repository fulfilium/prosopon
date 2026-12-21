use viewtree::Attr::{Class, Href, Type};
use viewtree::node::el;
use viewtree::{Node, Tag};

/// What a tap does: tell the page something, or go to a place in the address.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Go<A> {
    Act(A),
    Link(String),
}

impl<A: Clone + 'static> Go<A> {
    /// A button that sends the act, or a link to the place; `mark` adds what the caller's part says of it. With
    /// `None` it is a button that does nothing.
    pub(crate) fn tap(
        go: Option<Go<A>>,
        class: &str,
        kids: Vec<Node<A>>,
        mark: impl FnOnce(viewtree::node::El<A>, Option<&Go<A>>) -> viewtree::node::El<A>,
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
            None => mark(button(class), None).child(kids).node(),
        }
    }
}
