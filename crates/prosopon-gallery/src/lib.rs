//! The gallery: the component library's catalogue drawn on one page, each entry headed by its piece and its state.
//! The page takes no input and asks nothing of its host, so its acts, effects and slots are all `Never`.
#![forbid(unsafe_code)]

use components::catalogue;
use viewtree::node::{Never, Tag, el, text};
use viewtree::{Attr, Node, Program};

/// The page, as the host drives it.
pub struct Gallery;

/// One entry: its piece and state as a heading, then the piece drawn.
fn entry(piece: &str, state: &str, drawn: Node<()>) -> Node<()> {
    el(Tag::Section)
        .set(Attr::Class, "entry")
        .child(el(Tag::H2).child(text(format!("{piece}: {state}"))).node())
        .child(el(Tag::Div).set(Attr::Class, "frame").child(drawn).node())
        .node()
}

impl Program for Gallery {
    type Model = ();
    type Msg = ();
    type Effect = Never;
    type Flags = ();
    type Slot = Never;
    type Sub = Never;

    fn init((): ()) -> ((), Vec<Never>) {
        ((), Vec::new())
    }

    fn update((): &mut (), (): ()) -> Vec<Never> {
        Vec::new()
    }

    fn view((): &()) -> Node<()> {
        catalogue::all()
            .into_iter()
            .fold(el(Tag::Div), |page, c| {
                page.child(entry(c.piece, c.state, c.node))
            })
            .node()
    }
}

impl viewtree::host::Hosted for Gallery {
    type Told = Never;
    fn told(effect: Never, _: impl FnMut(Never) -> viewtree::Handle) -> Never {
        effect
    }

    type Input = Never;
    fn input(input: Never, _: impl FnOnce(viewtree::Handle) -> Option<Never>) -> Option<()> {
        match input {}
    }

    type Reply = Never;
    fn reply(
        reply: Never,
        _: Vec<u8>,
        _: impl FnOnce(viewtree::Handle) -> Option<Never>,
    ) -> Option<()> {
        match reply {}
    }
}

#[cfg(target_arch = "wasm32")]
viewtree::export_element!(GalleryPage = Gallery);
