//! A list of the person's own rows, each keyed, with an act on every row: add one, tick one. The rows are one part
//! that the view keeps, so the page has no store and no server.

use std::collections::BTreeMap;

use components::{
    Answered, Back, Go, Heard, Keyed, Tick, button, button_unavailable, checkbox, field, list,
    page as frame,
};
use components::{Field, Typed};
use viewtree::optic::All;
use viewtree::page::Page;
use viewtree::state::{Known, Set, Update};
use viewtree::{Node, Parts, view};

#[derive(Debug, Clone, Default, PartialEq, Hash)]
struct Item {
    name: String,
    done: bool,
}

type Items = BTreeMap<u8, Item>;

#[derive(Parts)]
#[expect(
    dead_code,
    reason = "a struct of parts names them; it is never a value"
)]
struct Todo {
    #[place(view)]
    items: Set<Items>,
    #[place(view)]
    draft: Set<String>,
}

#[derive(Debug, Clone)]
enum Act {
    Heard(Heard),
    Add,
    Flip(u8),
}

impl Page for Todo {
    type State = Todo;
    type Act = Act;
    type Effect = ();
    type Flags = ();

    fn init((): ()) -> (Vec<Act>, Vec<Self::Effect>) {
        (Vec::new(), Vec::new())
    }

    fn act(known: &Known<Todo>, act: Act) -> (Update<Todo>, Vec<Self::Effect>) {
        let items = &known.items.value;
        let update = match act {
            Act::Heard(Heard::Typed(Typed(words))) => Todo::draft(words),
            Act::Heard(_) => Update::none(),
            Act::Add if known.draft.value.is_empty() => Update::none(),
            Act::Add => {
                let id = items
                    .keys()
                    .next_back()
                    .map_or(0, |id| id.saturating_add(1));
                let mut next = items.clone();
                next.insert(
                    id,
                    Item {
                        name: known.draft.value.clone(),
                        done: false,
                    },
                );
                Todo::items(next).then(Todo::draft(String::new()))
            }
            Act::Flip(id) => {
                let mut next = items.clone();
                if let Some(item) = next.get_mut(&id) {
                    item.done = !item.done;
                }
                Todo::items(next)
            }
        };
        (update, Vec::new())
    }

    fn view(known: &Known<Todo>) -> Node<Act> {
        let draft = Field::new(
            "draft",
            "Next",
            Keyed::Line { most: None },
            known.draft.value.as_str(),
        );
        let rows = list(
            &All::<Items>::new(),
            &known.items.value,
            Answered::of(&known.items),
            0,
            "items",
            "Nothing to do yet.",
            &(),
            |_, item, _, ()| {
                let tick = if item.done { Tick::On } else { Tick::Off };
                checkbox(item.name.as_str(), tick, ())
            },
            |id| format!("item-{id}"),
            |id, ()| Act::Flip(*id),
        );
        let add = if known.draft.value.is_empty() {
            button_unavailable("Add", "Write something first")
        } else {
            button("Add", Go::Act(Act::Add))
        };
        let body = view! { Div "todo" [
            field(&draft, Act::Heard),
            add,
            rows,
        ] };
        frame("To do", Back::Nowhere, body)
    }
}

fn main() {
    let (acts, effects) = Todo::init(());
    assert!(acts.is_empty() && effects.is_empty());
}
