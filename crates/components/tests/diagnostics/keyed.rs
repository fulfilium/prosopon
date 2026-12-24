// A page draws the rows of a list that is a sequence with no key, so a row can only be found by where it stands.
use viewtree::optic::{Each, over};
use viewtree::state::{KnownPart, Part, Writers};
use viewtree::view;

#[derive(Clone, Debug, PartialEq, Hash)]
struct Book {
    title: String,
}

struct Books;

impl Part for Books {
    type Value = Vec<Book>;
    type Event = Book;
    type Key = u32;
    const WRITERS: Writers = Writers::One;
    fn apply(value: &mut Vec<Book>, book: &Book) {
        value.push(book.clone());
    }
    fn key(_: &Book) -> u32 {
        0
    }
}

fn main() {
    let known = KnownPart::<Books>::default();
    let _ = over(
        &Each::<Books>::new(),
        &known,
        0,
        &(),
        |_, book, _, ()| view! { P "para" [book.title.clone()] },
        |id| id.to_string(),
        |_, c: ()| c,
    );
}
