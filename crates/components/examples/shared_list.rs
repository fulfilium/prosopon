//! A shopping list that the people who share it keep together: its record, its page and the store of
//! record a demo page holds. The store refuses to take milk off, so the refused row can be seen.

use std::num::NonZeroU32;

use components::{
    Answered, Back, Field, Go, Heard, Keyed, Title, Typed, button, button_unavailable, column,
    field, item, list, page as frame,
};
use prodrome::literal::codec::Literal;
use prodrome::schema::Schema;
use prodrome::schema::headed::{Constructors, Event};
use prosopon::never::Never;
use prosopon_store::office::Office;
use prosopon_store::records::{self, Change, Entry, Kept, Records};
use prosopon_store::run::Run;
use prosopon_store::shelf::{Shelf, Stored};
use viewtree::Handle;
use viewtree::optic::Each;
use viewtree::page::{HostedPage, Page, Writes};
use viewtree::replica::Computes;
use viewtree::state::{Known, Set, Shared, Update};
use viewtree::{Node, Parts};

// The record: what the list keeps under each thing's name, and how a store writes it.

#[derive(Clone, Debug, PartialEq, Literal, Hash)]
struct Count {
    #[literal(with = records::not_zero)]
    count: NonZeroU32,
}

impl Kept for Count {
    const KIND: &'static str = "Shopping";
    const NAMED: &'static str = "item";
}

/// How many of each name are on the list: the shared part.
type Items = Records<Count>;

// The page. `shared` is stored and others write it, `view` is this tab's own.

#[derive(Parts)]
#[expect(
    dead_code,
    reason = "a struct of parts names them; it is never a value"
)]
#[store(Shelf<Items>)]
struct Shop {
    #[place(shared = "items")]
    items: Items,
    #[place(view)]
    draft: Set<String>,
}

#[derive(Clone, Debug)]
enum Act {
    Heard(Heard),
    Add,
    Remove(String),
}

/// Who writes, the number of this opening of the page, and the objects the store holds.
type Flags = (Run, String, u64, Stored);

type Effect = prosopon::Effect<Never, (), Never>;

impl Page for Shop {
    type State = Shop;
    type Act = Act;
    type Effect = Effect;
    type Flags = Flags;

    fn init(_: Flags) -> (Vec<Act>, Vec<Effect>) {
        (Vec::new(), Vec::new())
    }

    fn act(known: &Known<Shop>, act: Act) -> (Update<Shop>, Vec<Effect>) {
        let draft = known.draft.value.trim();
        let update = match act {
            Act::Heard(Heard::Typed(Typed(words))) => Shop::draft(words),
            Act::Heard(_) => Update::none(),
            Act::Add if draft.is_empty() => Update::none(),
            // A write to the shared part: the runtime applies it at once and sends it to the store. A name already on
            // the list is one more of it.
            Act::Add => {
                let had = known.items.value.get(draft);
                let count = had.map_or(NonZeroU32::MIN, |had| had.count.saturating_add(1));
                Shop::items(Change {
                    id: draft.to_owned(),
                    entry: Entry::Put(Count { count }),
                })
                .then(Shop::draft(String::new()))
            }
            // The removal beside the put that takes it back, which `undoable` offers on its notice.
            Act::Remove(name) => {
                let words = format!("Got {name}.");
                let removal = Change {
                    id: name,
                    entry: Entry::Remove,
                };
                let removed = Records::with_inverse(&known.items.value, removal);
                Update::undoable::<ShopItems>(words, removed)
            }
        };
        (update, Vec::new())
    }

    fn view(known: &Known<Shop>) -> Node<Act> {
        let draft = Field::new(
            "draft",
            "Buy",
            Keyed::Line { most: None },
            known.draft.value.as_str(),
        );
        let add = if known.draft.value.trim().is_empty() {
            button_unavailable("Add", "Write something first")
        } else {
            button("Add", Go::Act(Act::Add))
        };
        // `Each` over the part gives each row its mark, so a refused write says the store's words on its row. A
        // refused write is not in the value: a refused new name has no row.
        let rows = list(
            &Each::<Items>::new(),
            &known.items,
            Answered::of(&known.items),
            0,
            "items",
            "Nothing to buy.",
            &(),
            |name, Count { count }, mark, ()| {
                let facts = (count.get() > 1).then(|| format!("{count} of them"));
                item(Title::new(name.as_str()).facts(facts))
                    .press("Got it", ())
                    .draw(mark)
            },
            |name| format!("item-{name}"),
            |name, ()| Act::Remove(name.clone()),
        );
        let body = column([
            ("draft", field(&draft, Act::Heard)),
            ("add", add),
            ("items", rows),
        ]);
        frame("Shopping", Back::Nowhere, body)
    }
}

impl Writes for Shop {
    fn replica((run, actor, epoch, store): &Flags) -> <Self as Shared>::Replica {
        let shelf = Shelf::new(&Constructors::default(), *run, actor, *epoch, store);
        ShopReplica {
            store: shelf.expect("the page's own objects"),
            items: Computes::tab(),
        }
    }

    fn now(_: &Known<Shop>) -> u64 {
        0
    }
}

// What the browser and the page say to each other. This page asks nothing of the host.

impl HostedPage for Shop {
    type Told = prosopon::Effect<Handle, (), Never>;
    type Input = viewtree::node::Never;
    type Reply = prosopon::reply::Reply<Handle, Handle>;

    fn told(effect: Effect, ask: impl FnMut(Never) -> Handle) -> Self::Told {
        effect.map(ask)
    }

    fn input(input: Self::Input, _: impl FnOnce(Handle) -> Option<Never>) -> Option<Act> {
        match input {}
    }

    fn reply(_: Self::Reply, _: Vec<u8>, _: impl FnOnce(Handle) -> Option<Never>) -> Option<Act> {
        None
    }
}

// The element the page's `main.ts` makes.
#[cfg(target_arch = "wasm32")]
viewtree::export_element!(ShopPage = viewtree::page::Paged<Shop>);

// The store of record, held by the page for a demo. A server holds the same `Office`.

fn keeps_milk(event: &Event<Entry<Count>>) -> Option<String> {
    (event.key() == "milk" && *event.body() == Entry::Remove)
        .then(|| "Milk stays on the list.".to_owned())
}

fn open(run: Run) -> Result<Office<Items>, String> {
    let milk = Change {
        id: "milk".to_owned(),
        entry: Entry::Put(Count {
            count: NonZeroU32::MIN,
        }),
    };
    Ok(Office::open(
        &Constructors::default(),
        run,
        "shopping",
        "office",
        0,
        [milk],
    )?
    .judging(keeps_milk))
}

/// The flags a tab starts from, as JSON.
fn flags(office: &Office<Items>, run: Run, actor: &str, epoch: u64) -> Result<String, String> {
    serde_json::to_string(&(run, actor, epoch, office.frame(&[])?))
        .map_err(|error| error.to_string())
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub struct ShopOffice(Office<Items>);

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
impl ShopOffice {
    #[wasm_bindgen(constructor)]
    pub fn open(run: &str) -> Result<ShopOffice, String> {
        open(run.parse()?).map(ShopOffice)
    }

    pub fn flags(&self, run: &str, actor: &str, epoch: u32) -> Result<String, String> {
        flags(&self.0, run.parse()?, actor, u64::from(epoch))
    }

    pub fn send(&mut self, body: &str) -> Result<String, String> {
        self.0.send(body)
    }
}

fn main() -> Result<(), String> {
    let office = open(Run::from([1; 32]))?;
    let started = flags(&office, Run::from([2; 32]), "ada", 1)?;
    assert!(started.contains("milk"));
    let (acts, effects) = Shop::init(serde_json::from_str(&started).map_err(|e| e.to_string())?);
    assert!(acts.is_empty() && effects.is_empty());
    Ok(())
}
