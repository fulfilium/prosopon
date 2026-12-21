//! The laws of `Read`: the same as `Reading`'s for what stands, and a set of questions that `map` keeps and
//! `zip` joins.

use std::collections::{BTreeMap, BTreeSet};

use proptest::prelude::*;
use serde_json::{Value, json};
use viewtree::reads::{Newest, Question, Read, read};

macro_rules! question {
    ($name:ident, $text:literal) => {
        struct $name;
        impl Question for $name {
            const NAME: &'static str = $text;
            type Answer = u32;
        }
    };
}
question!(A, "a");
question!(B, "b");
question!(C, "c");

/// An answer that is missing, one that reads, or one that does not.
fn answer() -> impl Strategy<Value = Option<Value>> {
    prop_oneof![
        Just(None),
        any::<u32>().prop_map(|n| Some(json!(n))),
        Just(Some(json!("no")))
    ]
}

fn newest() -> impl Strategy<Value = Newest> {
    (answer(), answer(), answer(), any::<bool>()).prop_map(|(a, b, c, lost)| {
        let mut newest = Newest::default();
        let values: BTreeMap<String, Value> = [("a", a), ("b", b), ("c", c)]
            .into_iter()
            .filter_map(|(name, value)| value.map(|v| (name.to_owned(), v)))
            .collect();
        newest.hear(values);
        if lost {
            newest.lose();
        }
        newest
    })
}

const fn id(n: u32) -> u32 {
    n
}
const fn double(n: u32) -> u32 {
    n.wrapping_mul(2)
}
const fn succ(n: u32) -> u32 {
    n.wrapping_add(1)
}
const fn double_then_succ(n: u32) -> u32 {
    succ(double(n))
}
fn assoc(((a, b), c): ((u32, u32), u32)) -> (u32, (u32, u32)) {
    (a, (b, c))
}
fn both(pair: (u32, u32)) -> (u32, u32) {
    (double(pair.0), succ(pair.1))
}

proptest! {
    #[test]
    fn map_identity(n in newest()) {
        prop_assert_eq!(read(A).map(id).stand(&n), read(A).stand(&n));
    }

    #[test]
    fn map_composes(n in newest()) {
        prop_assert_eq!(
            read(A).map(double).map(succ).stand(&n),
            read(A).map(double_then_succ).stand(&n)
        );
    }

    #[test]
    fn zip_associates(n in newest()) {
        let left = read(A).zip(read(B)).zip(read(C)).map(assoc);
        let right = read(A).zip(read(B).zip(read(C)));
        prop_assert_eq!(left.stand(&n), right.stand(&n));
    }

    #[test]
    fn zip_commutes_with_map(n in newest()) {
        let mapped = read(A).map(double).zip(read(B).map(succ));
        let after = read(A).zip(read(B)).map(both);
        prop_assert_eq!(mapped.stand(&n), after.stand(&n));
    }

    #[test]
    fn zip_waits_for_both(n in newest()) {
        let zipped = read(A).zip(read(B)).stand(&n);
        let (a, b) = (read(A).stand(&n), read(B).stand(&n));
        prop_assert_eq!(zipped, a.both(&b).map(|(a, b)| (*a, *b)));
    }
}

fn asks<T: 'static>(read: &Read<T>) -> BTreeSet<&'static str> {
    read.questions().clone()
}

#[test]
fn a_read_asks_its_question() {
    assert_eq!(asks(&read(A)), BTreeSet::from(["a"]));
}

#[test]
fn map_keeps_the_questions() {
    assert_eq!(asks(&read(A).map(double)), asks(&read(A)));
}

#[test]
fn zip_asks_the_union() {
    let ab = read(A).zip(read(B));
    let bc = read(B).zip(read(C));
    assert_eq!(
        asks(&ab.clone().zip(bc.clone())),
        asks(&ab).union(&asks(&bc)).copied().collect()
    );
    assert_eq!(asks(&read(A).zip(read(A))), BTreeSet::from(["a"]));
}
