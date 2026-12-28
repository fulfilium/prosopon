//! The optic laws of `components::laws`, over random trees of products, sums and keyed maps to depth four, and the
//! composition theorem (§3.5): the laws that hold for a part hold for it drawn through any chain of optics.

use std::collections::BTreeMap;

use components::laws::{
    a_lazy_list_draws_what_a_plain_one_draws, get_put, keys_have_foci, over_is_still,
    preview_of_review, put_get, put_leaves_other_keys, put_put, review_of_preview, then_is_nested,
};
use proptest::prelude::*;
use viewtree::gap::Mark;
use viewtree::optic::{Each, Only, Optic, Prism, Put, Then, Via};
use viewtree::replica::Network;
use viewtree::state::{Kept, KnownPart, ObjectKey, Part, Said, Set, Standing, Writers, Written};
use viewtree::{Node, Parts};

#[derive(Clone, Debug, PartialEq, Hash)]
struct Item {
    n: i32,
    pending: Option<Written>,
}

#[derive(Clone, Debug, PartialEq, Hash)]
enum Tree {
    Leaf(Item),
    Prod(Vec<Tree>),
    Sum(Option<Box<Tree>>),
    Each(BTreeMap<u8, Tree>),
}

/// One way into a tree: a field of a product, the case of a sum, or the entries of a keyed map.
#[derive(Clone, Copy, Debug)]
enum Step {
    Field(usize),
    Case,
    Each,
}

/// A path of steps, as one optic whose key is the keys of its `Each` steps.
#[derive(Clone, Debug)]
struct Chain(Vec<Step>);

fn child<'a>(t: &'a Tree, step: Step, key: &mut std::slice::Iter<'_, u8>) -> Option<&'a Tree> {
    match (t, step) {
        (Tree::Prod(v), Step::Field(i)) => v.get(i),
        (Tree::Sum(Some(b)), Step::Case) => Some(b),
        (Tree::Each(m), Step::Each) => m.get(key.next()?),
        _ => None,
    }
}

fn child_mut<'a>(
    t: &'a mut Tree,
    step: Step,
    key: &mut std::slice::Iter<'_, u8>,
) -> Option<&'a mut Tree> {
    match (t, step) {
        (Tree::Prod(v), Step::Field(i)) => v.get_mut(i),
        (Tree::Sum(Some(b)), Step::Case) => Some(b),
        (Tree::Each(m), Step::Each) => m.get_mut(key.next()?),
        _ => None,
    }
}

fn walk(t: &Tree, steps: &[Step], at: &mut Vec<u8>, out: &mut Vec<Vec<u8>>) {
    let Some((&step, rest)) = steps.split_first() else {
        out.push(at.clone());
        return;
    };
    match (t, step) {
        (Tree::Prod(v), Step::Field(i)) => {
            if let Some(c) = v.get(i) {
                walk(c, rest, at, out);
            }
        }
        (Tree::Sum(Some(b)), Step::Case) => walk(b, rest, at, out),
        (Tree::Each(m), Step::Each) => {
            for (k, c) in m {
                at.push(*k);
                walk(c, rest, at, out);
                at.pop();
            }
        }
        _ => {}
    }
}

impl Optic<Tree> for Chain {
    type Key = Vec<u8>;
    type Focus = Tree;
    fn keys(&self, a: &Tree) -> Vec<Vec<u8>> {
        let mut out = Vec::new();
        walk(a, &self.0, &mut Vec::new(), &mut out);
        out
    }
    fn at<'a>(&self, a: &'a Tree, key: &Vec<u8>) -> Option<&'a Tree> {
        let mut key = key.iter();
        let found = self.0.iter().try_fold(a, |t, &s| child(t, s, &mut key))?;
        key.next().is_none().then_some(found)
    }
    fn mark<'a>(&self, a: &'a Tree, key: &Vec<u8>, now: u64) -> Mark<'a> {
        match self.at(a, key) {
            Some(Tree::Leaf(item)) => Mark::of(item.pending.as_ref(), Network::Online, now),
            _ => Mark::Quiet,
        }
    }
}

impl Put<Tree> for Chain {
    fn at_mut<'a>(&self, a: &'a mut Tree, key: &Vec<u8>) -> Option<&'a mut Tree> {
        let mut key = key.iter();
        let found = self
            .0
            .iter()
            .try_fold(a, |t, &s| child_mut(t, s, &mut key))?;
        key.next().is_none().then_some(found)
    }
}

/// The case of a sum, as a prism.
#[derive(Clone)]
struct SumCase;

impl Optic<Tree> for SumCase {
    type Key = ();
    type Focus = Tree;
    fn keys(&self, a: &Tree) -> Vec<()> {
        self.at(a, &()).map(|_| ()).into_iter().collect()
    }
    fn at<'a>(&self, a: &'a Tree, (): &()) -> Option<&'a Tree> {
        match a {
            Tree::Sum(Some(b)) => Some(b),
            _ => None,
        }
    }
}

impl Prism<Tree> for SumCase {
    fn review(&self, focus: Tree) -> Tree {
        Tree::Sum(Some(Box::new(focus)))
    }
}

fn written(at: u64, said: Said) -> Written {
    Written {
        at,
        standing: Standing {
            device: Kept::NotYet,
            others: BTreeMap::from([("record".to_owned(), said)]),
        },
        wait: None,
    }
}

fn pending() -> impl Strategy<Value = Option<Written>> {
    proptest::option::of(
        (
            0u64..30_000,
            prop_oneof![
                Just(Said::NotYet),
                "[a-z ]{1,8}".prop_map(|words| Said::Refused { words }),
            ],
        )
            .prop_map(|(at, said)| written(at, said)),
    )
}

fn item() -> impl Strategy<Value = Tree> {
    (-3i32..3, pending()).prop_map(|(n, pending)| Tree::Leaf(Item { n, pending }))
}

/// Any tree, to depth four.
fn tree() -> impl Strategy<Value = Tree> {
    item().prop_recursive(4, 24, 3, |inner| {
        prop_oneof![
            proptest::collection::vec(inner.clone(), 0..4).prop_map(Tree::Prod),
            proptest::option::of(inner.clone()).prop_map(|t| Tree::Sum(t.map(Box::new))),
            proptest::collection::btree_map(0u8..5, inner, 0..4).prop_map(Tree::Each),
        ]
    })
}

/// A tree that `steps` finds a focus in, at least once.
fn tree_for(steps: &[Step]) -> BoxedStrategy<Tree> {
    let Some((&step, rest)) = steps.split_first() else {
        return item().boxed();
    };
    let inner = tree_for(rest);
    match step {
        Step::Field(i) => (inner, proptest::collection::vec(item(), i..i + 2))
            .prop_map(move |(t, mut v)| {
                v.insert(i, t);
                v.truncate(i + 2);
                Tree::Prod(v)
            })
            .boxed(),
        Step::Case => inner.prop_map(|t| Tree::Sum(Some(Box::new(t)))).boxed(),
        Step::Each => proptest::collection::btree_map(0u8..5, inner, 1..4)
            .prop_map(Tree::Each)
            .boxed(),
    }
}

fn steps() -> impl Strategy<Value = Vec<Step>> {
    proptest::collection::vec(
        prop_oneof![
            (0usize..3).prop_map(Step::Field),
            Just(Step::Case),
            Just(Step::Each)
        ],
        0..=4,
    )
}

/// Two paths and a tree both find foci in: the second inside the foci of the first.
fn chains_and_tree() -> impl Strategy<Value = (Vec<Step>, Vec<Step>, Tree)> {
    (steps(), steps())
        .prop_filter("together at most four deep", |(a, b)| {
            a.len() + b.len() <= 4
        })
        .prop_flat_map(|(a, b)| {
            let both: Vec<Step> = a.iter().chain(&b).copied().collect();
            (Just(a), Just(b), tree_for(&both))
        })
}

/// A row that reads its focus, its mark and one more thing.
fn row<K>(_: &K, t: &Tree, mark: Mark<'_>, with: i32) -> Node<i32> {
    let n = if let Tree::Leaf(item) = t { item.n } else { 0 };
    components::item(components::Title::new("t").facts([if n < with { "low" } else { "high" }]))
        .press("p", n + with)
        .draw(mark)
}

fn the_other_rows_change(chain: &Chain) -> impl Fn(&mut Tree, &Vec<u8>) + '_ {
    move |a, key| {
        for k in chain.keys(a) {
            if &k != key
                && let Some(Tree::Leaf(item)) = chain.at_mut(a, &k)
            {
                item.n += 1;
                item.pending = Some(written(0, Said::Refused { words: "no".into() }));
            }
        }
    }
}

proptest! {
    #[test]
    fn a_chain_is_a_lens_prism_or_traversal_by_its_laws(
        (steps, _, tree) in chains_and_tree(),
        f in item(),
        g in item(),
    ) {
        let chain = Chain(steps);
        keys_have_foci(&chain, &tree);
        for key in chain.keys(&tree) {
            put_get(&chain, tree.clone(), &key, &f);
            get_put(&chain, tree.clone(), &key);
            put_put(&chain, &tree, &key, f.clone(), g.clone());
            put_leaves_other_keys(&chain, tree.clone(), &key, &f);
        }
    }

    #[test]
    fn the_sum_case_is_a_prism(tree in tree(), focus in tree_for(&[])) {
        preview_of_review(&SumCase, &focus);
        review_of_preview(&SumCase, &tree);
    }

    /// The composition theorem: the laws of a chain hold of two chains composed, whatever the two are.
    #[test]
    fn composing_keeps_every_law((outer, inner, tree) in chains_and_tree(), f in item(), now in 0u64..40_000) {
        let (outer, inner) = (Chain(outer), Chain(inner));
        then_is_nested(&outer, &inner, &tree, now);
        let both = Then(outer, inner);
        keys_have_foci(&both, &tree);
        for key in both.keys(&tree) {
            put_get(&both, tree.clone(), &key, &f);
            get_put(&both, tree.clone(), &key);
            put_leaves_other_keys(&both, tree.clone(), &key, &f);
        }
    }

    /// A filter keeps the laws of what it filters, and is the first optic where it keeps everything.
    #[test]
    fn a_filter_keeps_every_law((steps, _, tree) in chains_and_tree(), low in -3i32..3, now in 0u64..40_000) {
        let chain = Chain(steps);
        let kept = |_: &Vec<u8>, t: &Tree| !matches!(t, Tree::Leaf(item) if item.n < low);
        let only = Only(chain.clone(), kept);
        keys_have_foci(&only, &tree);
        let by_hand: Vec<_> = chain
            .keys(&tree)
            .into_iter()
            .filter(|key| chain.at(&tree, key).is_some_and(|t| kept(key, t)))
            .collect();
        prop_assert_eq!(only.keys(&tree), by_hand);
        for key in only.keys(&tree) {
            prop_assert_eq!(only.at(&tree, &key), chain.at(&tree, &key));
            prop_assert_eq!(only.mark(&tree, &key, now), chain.mark(&tree, &key, now));
        }
    }

    /// A row is drawn again when its focus, its mark or what else it reads changed, and else left as it was: the
    /// page is the plain list's either way.
    #[test]
    fn a_lazy_list_is_the_plain_one(
        trees in proptest::collection::vec((tree_for(&[Step::Each]), 0u64..40_000, -1i32..2), 1..5),
    ) {
        a_lazy_list_draws_what_a_plain_one_draws(
            &Chain(vec![Step::Each]), &trees, |k, t, mark, with| row(k, t, mark, *with), |key, n| (key.clone(), n),
        );
    }

    /// Stillness and the mark of a key, through a chain and through two composed.
    #[test]
    fn a_row_ignores_the_other_rows((outer, inner, tree) in chains_and_tree(), now in 0u64..40_000) {
        let both = Then(Chain(outer.clone()), Chain(inner.clone()));
        let chain = Chain(outer.into_iter().chain(inner).collect());
        for key in chain.keys(&tree) {
            over_is_still(&chain, &tree, &key, now, |k, t, mark, ()| row(k, t, mark, 0), the_other_rows_change(&chain));
        }
        for key in both.keys(&tree) {
            let scramble = |a: &mut Tree, key: &(Vec<u8>, Vec<u8>)| {
                for k in both.keys(a) {
                    if &k != key && let Some(Tree::Leaf(item)) = both.at_mut(a, &k) {
                        item.n += 1;
                    }
                }
            };
            over_is_still(&both, &tree, &key, now, |k, t, mark, ()| row(k, t, mark, 0), scramble);
        }
    }
}

/// A keyed part: each key holds a number, and an event sets it.
struct Bag;

impl Part for Bag {
    type Value = BTreeMap<u8, i32>;
    type Event = (u8, i32);
    type Key = u8;
    const WRITERS: Writers = Writers::Commute;
    fn apply(value: &mut Self::Value, (key, n): &(u8, i32)) {
        value.insert(*key, *n);
    }
    fn key((key, _): &(u8, i32)) -> u8 {
        *key
    }
}

#[derive(Parts)]
#[expect(
    dead_code,
    reason = "a struct of parts names them; it is never a value"
)]
struct Local {
    #[place(view)]
    bag: Bag,
    #[place(view)]
    name: Set<u8>,
}

/// The real optics: a field and a keyed part, composed. A key's mark is its own writes' and no other key's, and the
/// part beside it has none.
#[test]
fn a_key_is_marked_by_its_own_writes_only() {
    let mut known = <Local as viewtree::state::Parts>::Known::default();
    known.bag.value = BTreeMap::from([(1, 10), (2, 20)]);
    let refused = Said::Refused {
        words: "No.".into(),
    };
    let own = vec![(ObjectKey("a".into()), written(0, refused))];
    known.bag.own.insert(2, own);

    let bag = Then(Via::<Local, LocalBag>::new(), Each::<Bag>::new());
    assert_eq!(bag.keys(&known), [((), 1), ((), 2)]);
    assert_eq!(bag.mark(&known, &((), 1), 0), Mark::Quiet);
    assert_eq!(
        bag.mark(&known, &((), 2), 0),
        Mark::Refused { words: "No." }
    );
    then_is_nested(
        &Via::<Local, LocalBag>::new(),
        &Each::<Bag>::new(),
        &known,
        0,
    );
    let _: &KnownPart<Bag> = Via::<Local, LocalBag>::new()
        .at(&known, &())
        .expect("one focus");
}
