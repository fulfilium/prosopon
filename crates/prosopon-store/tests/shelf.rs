//! A shelf over the reference todo schema: a write is read at once, settles once it is under the store's heads, and
//! leaves the value once the store refuses it.

use std::collections::BTreeSet;

use prodrome::composed::{self, Composed};
use prodrome::event::{Envelope, TodoEvent, canonical, canonical_envelope, mk_created, seal_hash};
use prodrome::genesis::mk_genesis;
use prodrome::literal::Datetime;
use prodrome::reference::Todo;
use prodrome::schema::Schema;
use prodrome::schema::both::Both;
use prodrome::schema::side::Side;
use prodrome_wasm_exports::Replica;
use prosopon_store::shelf::{Object, Recorded, Shelf, Stored};
use viewtree::page::Replica as _;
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

fn genesis() -> Object {
    let genesis: Envelope<Kind> = Envelope::Genesis(
        mk_genesis("example.test", &"0".repeat(32)).expect("a genesis with a plain name prints"),
    );
    Object {
        hash: seal_hash(&genesis).to_hex(),
        text: canonical_envelope(&genesis),
        refused: None,
    }
}

fn keys(shelf: &Shelf<Titles>) -> Vec<ObjectKey> {
    let mut own: Vec<(u64, ObjectKey)> = shelf
        .read()
        .expect("the shelf reads")
        .own
        .into_iter()
        .map(|(key, (_, at))| (at, key))
        .collect();
    own.sort();
    own.into_iter().map(|(_, key)| key).collect()
}

#[test]
fn writes_settle_under_the_heads_and_refused_writes_leave_the_value() {
    let mut shelf: Shelf<Titles> =
        Shelf::new("ada", 0, vec![genesis()]).expect("the genesis reads");
    shelf.seal(&"milk".to_owned(), 5).expect("a write seals");
    let first = keys(&shelf)[0].clone();
    let read = shelf.read().expect("the shelf reads");
    assert_eq!(read.value, BTreeSet::from(["milk".to_owned()]));
    assert!(read.settled.is_empty() && read.refused.is_empty());

    shelf
        .join(Stored {
            objects: Vec::new(),
            heads: vec![first.0.clone()],
        })
        .expect("the store's heads join");
    assert_eq!(
        shelf.read().expect("the shelf reads").settled,
        BTreeSet::from([first.clone()])
    );

    shelf.seal(&"eggs".to_owned(), 5).expect("a write seals");
    shelf.seal(&"bread".to_owned(), 5).expect("a write seals");
    let own = keys(&shelf);
    assert_eq!(own.len(), 3, "each write is stamped after the last");
    let refused = shelf.object(&own[1]).expect("the shelf holds its write");
    shelf
        .join(Stored {
            objects: vec![Object {
                refused: Some("No such row.".to_owned()),
                ..refused
            }],
            heads: Vec::new(),
        })
        .expect("the refusal joins");
    let read = shelf.read().expect("the shelf reads");
    assert_eq!(read.settled, BTreeSet::from([first]));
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
