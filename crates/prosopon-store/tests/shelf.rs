//! A shelf over the reference todo schema: a write is read at once, settles once it is under the store's heads, and
//! leaves the value once the store refuses it. A value the store of record computed reads at the heads it names, with
//! the person's writes those heads do not cover applied over it.

use std::collections::{BTreeMap, BTreeSet};

use prodrome::composed::{self, Composed};
use prodrome::event::{TodoEvent, canonical, mk_created};
use prodrome::literal::Datetime;
use prodrome::reference::Todo;
use prodrome::schema::Schema;
use prodrome::schema::both::Both;
use prodrome::schema::side::Side;
use prodrome_wasm_exports::Replica;
use prosopon_store::shelf::{Folded, Object, Recorded, Shelf, Stored, Value, Valued, genesis};
use viewtree::replica::{Computes, Reading, Store as _, Writes};
use viewtree::state::{ObjectKey, Part, Writers};

type Kind = Composed<Todo>;

/// The titles of the todos made.
struct Titles;

impl Part for Titles {
    type Value = BTreeSet<String>;
    type Event = String;
    type Key = String;
    const WRITERS: Writers = Writers::Commute;
    fn apply(value: &mut Self::Value, event: &String) {
        value.insert(event.clone());
    }
    fn key(event: &String) -> String {
        event.clone()
    }
}

impl Recorded for Titles {
    type Kind = Kind;
    fn vocabulary() -> Result<<Kind as Schema>::Vocabulary, String> {
        composed::vocabulary::<Todo>().map_err(|e| e.to_string())
    }
    fn print(event: &String, at: Datetime, actor: &str) -> Result<String, String> {
        let made = mk_created::<Todo>(event, at, actor, event, "").map_err(|e| e.to_string())?;
        Ok(canonical(
            &Both::<_, prodrome::definitions::Definitions>::of(Side::Left(made)),
        ))
    }
}

impl Folded<Titles> for Titles {
    fn read(replica: &Replica<Kind>) -> Result<BTreeSet<String>, String> {
        Ok(replica
            .read()?
            .nodes
            .iter()
            .filter_map(|node| match node.event().map(Both::side) {
                Some(Side::Left(TodoEvent::Created(made))) => Some(made.text.clone()),
                _ => None,
            })
            .collect())
    }
}

fn reading(shelf: &Shelf<Titles>, computes: &Computes<Shelf<Titles>, Titles>) -> Reading<Titles> {
    computes
        .read(shelf, &Writes::of(shelf).expect("the shelf reads"))
        .expect("the shelf reads")
}

fn keys(shelf: &Shelf<Titles>) -> Vec<ObjectKey> {
    let mut own: Vec<(u64, ObjectKey)> = shelf
        .own()
        .expect("the shelf reads")
        .into_iter()
        .map(|own| (own.at, own.key))
        .collect();
    own.sort();
    own.into_iter().map(|(_, key)| key).collect()
}

#[test]
fn writes_settle_under_the_heads_and_refused_writes_leave_the_value() {
    let mut shelf: Shelf<Titles> = Shelf::new(
        "ada",
        0,
        vec![genesis::<Titles>("example.test").expect("a genesis with a plain name prints")],
    )
    .expect("the genesis reads");
    let tab = Computes::tab();
    shelf.seal(&"milk".to_owned(), 5).expect("a write seals");
    let first = keys(&shelf)[0].clone();
    let read = reading(&shelf, &tab);
    assert_eq!(read.value, BTreeSet::from(["milk".to_owned()]));
    assert_eq!(read.own.keys().collect::<Vec<_>>(), [&first]);
    assert!(read.refused.is_empty());

    shelf
        .join(&Stored {
            objects: Vec::new(),
            heads: vec![first.0.clone()],
            values: BTreeMap::new(),
        })
        .expect("the store's heads join");
    assert!(read_own(&shelf, &tab).is_empty(), "the write is settled");

    shelf.seal(&"eggs".to_owned(), 5).expect("a write seals");
    shelf.seal(&"bread".to_owned(), 5).expect("a write seals");
    let own = keys(&shelf);
    assert_eq!(own.len(), 3, "each write is stamped after the last");
    let refused = shelf.object(&own[1]).expect("the shelf holds its write");
    shelf
        .join(&Stored {
            objects: vec![Object {
                refused: Some("No such row.".to_owned()),
                ..refused
            }],
            heads: Vec::new(),
            values: BTreeMap::new(),
        })
        .expect("the refusal joins");
    let read = reading(&shelf, &tab);
    assert_eq!(
        read.own.keys().collect::<BTreeSet<_>>(),
        BTreeSet::from([&own[1], &own[2]]),
        "the first write stays settled"
    );
    assert_eq!(
        read.refused.into_iter().collect::<Vec<_>>(),
        vec![(own[1].clone(), "No such row.".to_owned())],
        "a write about another row does not rest on the refused one"
    );
    assert_eq!(
        read.value,
        BTreeSet::from(["milk".to_owned(), "bread".to_owned()])
    );
}

fn read_own(shelf: &Shelf<Titles>, computes: &Computes<Shelf<Titles>, Titles>) -> Vec<ObjectKey> {
    reading(shelf, computes).own.into_keys().collect()
}

#[test]
fn a_value_the_store_computed_reads_at_its_heads_with_the_writes_it_does_not_cover() {
    let mut shelf: Shelf<Titles> = Shelf::new(
        "ada",
        0,
        vec![genesis::<Titles>("example.test").expect("a genesis with a plain name prints")],
    )
    .expect("the genesis reads");
    let mut server = Computes::server("titles");
    let read_before = reading(&shelf, &server);
    assert_eq!(read_before.at, None, "no answer has come");

    shelf.seal(&"milk".to_owned(), 5).expect("a write seals");
    shelf.seal(&"eggs".to_owned(), 6).expect("a write seals");
    let own = keys(&shelf);
    let answer = Stored {
        objects: Vec::new(),
        heads: Vec::new(),
        values: BTreeMap::from([(
            "titles".to_owned(),
            Valued {
                heads: vec![own[0].0.clone()],
                value: Value(serde_json::json!(["milk", "tea"])),
            },
        )]),
    };
    let wire: Stored = prodrome_json::from_str(&serde_json::to_string(&answer).expect("prints"))
        .expect("the answer reads back");
    assert_eq!(wire, answer);
    shelf.join(&answer).expect("the answer joins");
    server.heard(&shelf, &answer).expect("the answer reads");

    let read = reading(&shelf, &server);
    assert_eq!(
        read.value,
        BTreeSet::from(["milk".to_owned(), "tea".to_owned(), "eggs".to_owned()]),
        "the store's value, and the write its heads do not cover"
    );
    assert_eq!(
        read.at,
        Some(BTreeMap::from([(
            "store".to_owned(),
            vec![own[0].0.clone()]
        )]))
    );
    assert_eq!(
        read.own.keys().collect::<Vec<_>>(),
        [&own[1]],
        "the heads raise the frontier"
    );
}
