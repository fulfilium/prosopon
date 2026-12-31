//! What hearing a message costs a page: a copy of its model is made for the older lists that it may have to keep, so
//! a page that somebody looks at with no row in view, which keeps none, copies no model however often it hears.

use std::cell::Cell;

use viewtree::node::{el, text};
use viewtree::program::Hearing;
use viewtree::{Covered, Node, Program, Runtime, Tag};

thread_local!(static COPIES: Cell<u32> = const { Cell::new(0) });

struct Heard(u32);

impl Clone for Heard {
    fn clone(&self) -> Self {
        COPIES.set(COPIES.get() + 1);
        Self(self.0)
    }
}

struct Count;

impl Program for Count {
    type Model = Heard;
    type Msg = ();
    type Effect = ();
    type Flags = ();
    type Slot = ();
    type Sub = ();

    fn init((): ()) -> (Heard, Vec<()>) {
        (Heard(0), Vec::new())
    }

    fn update(model: &mut Heard, (): ()) -> Vec<()> {
        model.0 += 1;
        Vec::new()
    }

    fn view(model: &Heard) -> Node<()> {
        el(Tag::Div).child(text(model.0.to_string())).node()
    }
}

#[test]
fn a_page_with_no_row_in_view_hears_without_copying_its_model() {
    let (mut page, _) = Runtime::<Count>::start(());
    for hearing in [
        Hearing::Reading,
        Hearing::Load,
        Hearing::Asked,
        Hearing::Own,
    ] {
        page.hear((), hearing, &Covered::default());
    }
    assert_eq!((page.seen().0, COPIES.get()), (4, 0));
}
