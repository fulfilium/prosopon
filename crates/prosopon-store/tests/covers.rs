//! Law 3 over two real replicas: a state that holds another device's write and not the person's is not the
//! person's answer, and the state that merges both is. A turn ends when the box no longer waits on it, or
//! refused it, and never otherwise.

use std::collections::BTreeMap;

use prodrome::composed::{self, Composed};
use prodrome::event::{Envelope, canonical, canonical_envelope, mk_created, seal_hash};
use prodrome::genesis::mk_genesis;
use prodrome::literal::Datetime;
use prodrome::reference::Todo;
use prodrome::schema::both::Both;
use prodrome::schema::side::Side;
use prodrome::store::{MemoryStore, Replica as _, Sender};
use prodrome_wasm_exports::{Replica, append};
use proptest::prelude::*;
use prosopon_store::covers::covers;
use serde_json::{Value, json};
use viewtree::At;
use viewtree::Turn;

type Kind = Composed<Todo>;

/// The genesis of a store, as the objects a replica is sent.
fn genesis() -> Vec<Value> {
    let genesis: Envelope<Kind> =
        Envelope::Genesis(mk_genesis("example", &"0".repeat(32)).expect("a genesis"));
    let name = seal_hash(&genesis);
    let print = canonical_envelope(&genesis).into_bytes();
    let store = MemoryStore::<Kind>::at(composed::vocabulary::<Todo>().expect("a schema"));
    store
        .receive([name].into(), &|_| Some(print.clone()), Sender::Stranger)
        .expect("begins");
    vec![json!({ "hash": name.to_hex(), "text": String::from_utf8(print).expect("text") })]
}

fn replica(objects: &[Value]) -> Replica<Kind> {
    Replica::<Kind>::composed(&json!(objects).to_string(), Sender::Stranger).expect("a replica")
}

/// A device that writes `count` todos, each its own chain, named `{who}{n}` over what it holds: the objects it sent, and the name of
/// each write.
fn writes(who: &str, count: u8) -> (Vec<Value>, Vec<String>) {
    let mut held = replica(&genesis());
    let mut sent = Vec::new();
    let mut names = Vec::new();
    for n in 0..count {
        let created = mk_created::<Todo>(
            &format!("{who}{n}"),
            Datetime::new(2026, 9, 1, 9, 0, 0, 0).expect("an instant"),
            "ada",
            "A todo",
            "",
        )
        .expect("a todo");
        let event: Both<_, prodrome::definitions::Definitions> = Both::of(Side::Left(created));
        let answer: Value =
            serde_json::from_str(&append(&mut held, &canonical(&event), None).expect("appends"))
                .expect("JSON");
        names.push(answer["hash"].as_str().expect("a name").to_owned());
        sent.extend(answer["objects"].as_array().expect("objects").clone());
    }
    (sent, names)
}

fn state(heads: &[String], waiting: &[String]) -> At {
    At {
        read: BTreeMap::from([("todos".to_owned(), heads.to_vec())]),
        waiting: waiting.to_vec(),
        refused: Vec::new(),
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(16))]

    #[test]
    fn the_other_devices_state_does_not_include_the_persons_write(mine in 1..4u8, theirs in 1..4u8) {
        let (mine_sent, mine_names) = writes("p", mine);
        let (theirs_sent, theirs_names) = writes("q", theirs);
        let both: Vec<Value> = genesis().into_iter().chain(mine_sent).chain(theirs_sent).collect();
        let merged = replica(&both);
        let pending: BTreeMap<Turn, &str> = mine_names
            .iter()
            .enumerate()
            .map(|(n, name)| (Turn(u32::try_from(n).expect("a few")), name.as_str()))
            .collect();

        let theirs_only = state(&theirs_names, &[]);
        let alone = covers(&merged, Some(&theirs_only), &pending).expect("reads");
        prop_assert!(alone.includes.is_empty() && alone.ends.is_empty());

        let heads: Vec<String> = mine_names.iter().chain(&theirs_names).cloned().collect();
        let all = covers(&merged, Some(&state(&heads, &[])), &pending).expect("reads");
        prop_assert_eq!(all.includes.len(), usize::from(mine));
        prop_assert_eq!(&all.ends, &all.includes);

        let last = Turn(u32::from(mine) - 1);
        let open = covers(&merged, Some(&state(&heads, &mine_names[mine_names.len() - 1..])), &pending).expect("reads");
        prop_assert!(open.includes.contains(&last) && !open.ends.contains(&last));
        prop_assert_eq!(open.ends.len(), usize::from(mine) - 1);

        // A write the box refused is in no state, and its turn has ended all the same.
        let refused_name = &mine_names[mine_names.len() - 1];
        let marked: Vec<Value> = both
            .iter()
            .map(|object| {
                if object["hash"].as_str() == Some(refused_name) {
                    json!({ "hash": object["hash"], "text": object["text"], "refused": "no" })
                } else {
                    object.clone()
                }
            })
            .collect();
        let refusal = covers(&replica(&marked), Some(&state(&theirs_names, &[])), &pending).expect("reads");
        prop_assert_eq!(refusal.ends, [last].into());
        prop_assert!(refusal.includes.is_empty());

        let nothing = covers(&merged, None, &pending).expect("reads");
        prop_assert!(nothing.includes.is_empty());
    }
}
