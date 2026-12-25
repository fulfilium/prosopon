//! The gallery: the component library's catalogue drawn on one page, each entry headed by its piece and its state.
//! The page takes no input and asks nothing of its host, so its acts, effects and slots are all `Never`.
#![forbid(unsafe_code)]

use components::catalogue;
use viewtree::node::{El, Never, Tag, el, text};
use viewtree::{Attr, Node, Program};

/// The page, as the host drives it.
pub struct Gallery;

/// One entry: its piece and state as a heading, then the piece drawn in a frame that the page knows by the piece.
fn entry(piece: &str, state: &str, drawn: Node<()>) -> Node<()> {
    el(Tag::Section)
        .set(Attr::Class, "example")
        .child(el(Tag::H2).child(text(format!("{piece}: {state}"))).node())
        .child(
            el(Tag::Div)
                .set(Attr::Class, format!("frame {piece}"))
                .child(drawn)
                .node(),
        )
        .node()
}

/// The host draws a notice's box (`toast.ts`), so no piece does: these hold it still, its words and its one press.
fn toasts(page: El<()>) -> El<()> {
    let toast = |words: &str| {
        partnames::view! { Div "toast" [
            text(words.to_owned()),
            partnames::view! { Button { Attr::Type => "button" } [text("Undo".to_owned())] },
        ] }
    };
    page.child(entry("toast", "one line", toast("Deleted.")))
        .child(entry(
            "toast",
            "two lines",
            toast("This is too long for one message. Send it in parts."),
        ))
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
        let page = catalogue::all().into_iter().fold(el(Tag::Div), |page, c| {
            page.child(entry(c.piece, c.state, c.node))
        });
        toasts(page).node()
    }
}

impl viewtree::host::Silent for Gallery {}

#[cfg(target_arch = "wasm32")]
viewtree::export_element!(GalleryPage = Gallery);
