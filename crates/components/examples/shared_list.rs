//! A shopping list that the people who share it keep together: its schema, its shared part, its page and the store of
//! record a demo page holds. The store refuses to take milk off, so the refused row can be seen.

use std::collections::BTreeMap;
use std::num::NonZeroU32;

use components::{
    Answered, Back, Field, Go, Heard, Kind, Typed, button, button_unavailable, field, item, list,
    page as frame,
};
use prodrome::event::{Actor, canonical};
use prodrome::fold::sole::{One, Only, Whole};
use prodrome::literal::codec::{self, Constructor, Fields};
use prodrome::literal::{Datetime, ProdromeError, Value};
use prodrome::schema::Schema;
use prodrome::schema::headed::{Body, Event};
use prodrome_wasm_exports::Replica;
use prosopon_store::office::Office;
use prosopon_store::shelf::{Folded, Object, Recorded, Shelf};
use viewtree::Handle;
use viewtree::optic::Each;
use viewtree::page::{HostedPage, Page, Writes};
use viewtree::replica::Computes;
use viewtree::state::{Known, Part, Set, Shared, Update, Writers};
use viewtree::{Node, Parts, view};

// The schema: how a write is stored. A write is about one key, here the thing's name. A put says how many.

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Entry {
    Put(NonZeroU32),
    Remove,
}

const PUT: Constructor = ("Put", &["item", "at", "actor", "count"]);
const REMOVE: Constructor = ("Removed", &["item", "at", "actor"]);

impl Body for Entry {
    type Key = String;
    type Register = Only;
    type Registers<'a> = One<'a, Whole<Event<Entry>>>;
    type Refusal = std::convert::Infallible;

    const NAME: &'static str = "Shopping";
    const EVENTS: &'static [Constructor] = &[PUT, REMOVE];

    fn writes(&self) -> impl Iterator<Item = Only> {
        Some(Only).into_iter()
    }

    fn fields(&self) -> (Constructor, Vec<Value>) {
        match self {
            Self::Put(count) => (PUT, vec![Value::int(count.get().into())]),
            Self::Remove => (REMOVE, Vec::new()),
        }
    }

    fn parse(fields: &mut Fields) -> Result<Event<Self>, ProdromeError> {
        let entry = match fields.name() {
            "Put" => {
                let count = NonZeroU32::new(fields.get("count")?);
                Self::Put(count.ok_or_else(|| ProdromeError::invalid("none of it".to_owned()))?)
            }
            "Removed" => Self::Remove,
            other => return Err(codec::no_arm(Self::NAME, other)),
        };
        let Ok(event) = Event::new(
            fields.get("item")?,
            fields.get("at")?,
            fields.get("actor")?,
            entry,
        );
        Ok(event)
    }
}

// The shared part: the value the page reads, and how one write changes it.

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Change {
    name: String,
    entry: Entry,
}

impl viewtree::Kinded for Change {
    fn kind(&self) -> &'static str {
        match self.entry {
            Entry::Put(_) => "Put",
            Entry::Remove => "Removed",
        }
    }
}

/// How many of each name are on the list.
struct Items;

impl Part for Items {
    type Value = BTreeMap<String, NonZeroU32>;
    type Event = Change;
    type Key = String;
    const WRITERS: Writers = Writers::MultiValue;

    fn apply(value: &mut Self::Value, change: &Change) {
        match change.entry {
            Entry::Put(count) => {
                value.insert(change.name.clone(), count);
            }
            Entry::Remove => {
                value.remove(&change.name);
            }
        }
    }

    fn key(change: &Change) -> String {
        change.name.clone()
    }
}

impl Recorded for Items {
    type Kind = Event<Entry>;

    fn vocabulary() -> Result<<Event<Entry> as Schema>::Vocabulary, String> {
        Ok(<<Event<Entry> as Schema>::Vocabulary as Default>::default())
    }

    fn print(change: &Change, at: Datetime, actor: &str) -> Result<String, String> {
        let actor = Actor::new(actor).map_err(|refused| refused.to_string())?;
        let Ok(event) = Event::new(change.name.clone(), at, actor, change.entry.clone());
        Ok(canonical(&event))
    }
}

impl Folded<Items> for Items {
    fn read(replica: &Replica<Event<Entry>>) -> Result<Self::Value, String> {
        let read = replica.read().map_err(|refusal| refusal.clone())?;
        let mut value = BTreeMap::new();
        for event in read.events() {
            let change = Change {
                name: event.key().clone(),
                entry: event.body().clone(),
            };
            Self::apply(&mut value, &change);
        }
        Ok(value)
    }
}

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
type Flags = (String, u64, Vec<Object>);

type Effect = prosopon::Effect<Change, (), prosopon::never::Never>;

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
            Act::Add => Shop::items(Change {
                name: draft.to_owned(),
                entry: Entry::Put(
                    (known.items.value.get(draft))
                        .map_or(NonZeroU32::MIN, |had| had.saturating_add(1)),
                ),
            })
            .then(Shop::draft(String::new())),
            Act::Remove(name) => Shop::items(Change {
                name,
                entry: Entry::Remove,
            }),
        };
        (update, Vec::new())
    }

    fn view(known: &Known<Shop>) -> Node<Act> {
        let draft = Field::new(
            "draft",
            "Buy",
            Kind::Line { most: None },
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
            |name, count, mark| {
                let facts = (count.get() > 1).then(|| format!("{count} of them"));
                item(name.as_str(), facts.unwrap_or_default())
                    .press("Got it", ())
                    .draw(mark)
            },
            |name| format!("item-{name}"),
            |name, ()| Act::Remove(name.clone()),
        );
        let body = view! { Div "shop" [ field(&draft, Act::Heard), add, rows, ] };
        frame("Shopping", Back::Nowhere, body)
    }
}

impl Writes for Shop {
    fn replica((actor, epoch, objects): &Flags) -> <Self as Shared>::Replica {
        let shelf = Shelf::new(actor, *epoch, objects.clone());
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
    type Told = prosopon::Effect<Handle, (), prosopon::never::Never>;
    type Input = viewtree::node::Never;
    type Reply = prosopon::reply::Reply<Handle, Handle>;

    fn told(effect: Effect, ask: impl FnMut(Change) -> Handle) -> Self::Told {
        effect.map(ask)
    }

    fn input(input: Self::Input, _: impl FnOnce(Handle) -> Option<Change>) -> Option<Act> {
        match input {}
    }

    fn reply(_: Self::Reply, _: Vec<u8>, _: impl FnOnce(Handle) -> Option<Change>) -> Option<Act> {
        None
    }
}

// The element the page's `main.ts` makes.
#[cfg(target_arch = "wasm32")]
viewtree::export_element!(ShopPage = viewtree::page::Paged<Shop>);

// The store of record, held by the page for a demo. A server holds the same `Office`.

fn keeps_milk(event: &Event<Entry>) -> Option<String> {
    (event.key() == "milk" && *event.body() == Entry::Remove)
        .then(|| "Milk stays on the list.".to_owned())
}

fn open() -> Result<Office<Items>, String> {
    let milk = Change {
        name: "milk".to_owned(),
        entry: Entry::Put(NonZeroU32::MIN),
    };
    Ok(Office::open("shopping", "office", 0, [milk])?.judging(keeps_milk))
}

/// The flags a tab starts from, as JSON.
fn flags(office: &Office<Items>, actor: &str, epoch: u64) -> Result<String, String> {
    serde_json::to_string(&(actor, epoch, office.frame(&[])?.objects))
        .map_err(|error| error.to_string())
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub struct ShopOffice(Office<Items>);

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
impl ShopOffice {
    #[wasm_bindgen(constructor)]
    pub fn open() -> Result<ShopOffice, String> {
        open().map(ShopOffice)
    }

    pub fn flags(&self, actor: &str, epoch: u32) -> Result<String, String> {
        flags(&self.0, actor, u64::from(epoch))
    }

    pub fn send(&mut self, body: &str) -> Result<String, String> {
        self.0.send(body)
    }
}

fn main() -> Result<(), String> {
    let office = open()?;
    let started = flags(&office, "ada", 1)?;
    assert!(started.contains("milk"));
    let (acts, effects) = Shop::init(serde_json::from_str(&started).map_err(|e| e.to_string())?);
    assert!(acts.is_empty() && effects.is_empty());
    Ok(())
}
