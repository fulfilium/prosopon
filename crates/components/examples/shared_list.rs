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
use prosopon::Device;
use prosopon::never::Never;
use prosopon_store::office::{Asks, Office};
use prosopon_store::proof::{Session, Writer};
use prosopon_store::records::{self, Change, Entry, Kept, Records};
use prosopon_store::run::Run;
use prosopon_store::server::{Server, Stored};
use prosopon_store::shelf::Shelf;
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
#[store(Shelf<Items, Session, Server>)]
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

/// Who writes in which opening of the page, the objects the store holds, and what the device kept of them.
type Flags = ((Run, String, u64), Stored, Device);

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
            // A write to the shared part: the runtime applies it at once and sends it. A name already on the list
            // is one more of it.
            Act::Add => {
                let had = known.items.value.get(draft);
                let count = had.map_or(NonZeroU32::MIN, |had| had.count.saturating_add(1));
                Shop::items(Change {
                    id: draft.to_owned(),
                    entry: Entry::Put(Count { count }),
                })
                .then(Shop::draft(String::new()))
            }
            // `undoable` offers the put that takes the removal back.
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
        // `Each` over the part gives each row its mark, so a refused write says the store's words on its row. It
        // is not in the value: a refused new name has no row.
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
    fn replica(((run, actor, epoch), store, device): &Flags) -> <Self as Shared>::Replica {
        let shelf = Writer::session(*run, actor, *epoch)
            .and_then(|writer| Shelf::open(&Constructors::default(), writer, store, device));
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
        Writer::session(run, "office", 0)?,
        "shopping",
        [milk],
    )?
    .judging(keeps_milk as Asks<Items>))
}

/// The flags a tab starts from, as JSON.
fn flags(
    office: &Office<Items>,
    run: Run,
    actor: &str,
    epoch: u64,
    device: &Device,
) -> Result<String, String> {
    serde_json::to_string(&((run, actor, epoch), office.frame(&[])?, device))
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

    /// `device` is what the store of the signed-in person on this device held as the page opened.
    pub fn flags(
        &self,
        run: &str,
        actor: &str,
        epoch: u32,
        device: &str,
    ) -> Result<String, String> {
        let device = prodrome_json::from_str(device).map_err(|error| error.to_string())?;
        flags(&self.0, run.parse()?, actor, u64::from(epoch), &device)
    }

    /// `actor` is who is signed in.
    pub fn send(&mut self, actor: &str, body: &str) -> Result<String, String> {
        let actor = prodrome::event::Actor::new(actor).map_err(|error| error.to_string())?;
        self.0.send(&actor, body)
    }
}

fn main() -> Result<(), String> {
    let office = open(Run::from([1; 32]))?;
    let started = flags(&office, Run::from([2; 32]), "ada", 1, &Device::Barred)?;
    assert!(started.contains("milk"));
    let (acts, effects) = Shop::init(prodrome_json::from_str(&started).map_err(|e| e.to_string())?);
    assert!(acts.is_empty() && effects.is_empty());
    Ok(())
}
