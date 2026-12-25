//! The laws of `Read`: the same as `Reading`'s for what stands, and a set of questions that `map` keeps and
//! `zip` joins.

use std::collections::BTreeSet;

use proptest::prelude::*;
use viewtree::Program;
use viewtree::kit::Reading;
use viewtree::node::{Node, Tag, el};
use viewtree::reads::{
    Body, Defines, Fetching, Frame, Head, Msg, Newest, Page, Plain, Question, Read, Reads,
    Standing, head, page, read, read_after,
};
use viewtree::view;

/// A question with a path, the answer a number.
#[derive(Debug, Clone)]
struct At(String);

impl Question for At {
    type Answer = u32;
    fn path(&self) -> String {
        self.0.clone()
    }
}

const PATHS: [&str; 3] = ["/a", "/b", "/c"];

fn at(i: usize) -> At {
    At(PATHS[i].to_owned())
}

fn path() -> impl Strategy<Value = At> {
    (0..PATHS.len()).prop_map(at)
}

/// A body that is missing, one that reads, or one that does not.
fn body() -> impl Strategy<Value = Option<Vec<u8>>> {
    prop_oneof![
        Just(None),
        any::<u32>().prop_map(|n| Some(n.to_string().into_bytes())),
        Just(Some(b"\"no\"".to_vec()))
    ]
}

/// An answer heard at the epoch, which the reads of a value do not look at.
fn answer(path: &str, body: Vec<u8>) -> Body {
    Body {
        path: path.to_owned(),
        body,
        at: 0,
    }
}

fn newest() -> impl Strategy<Value = Newest> {
    (
        proptest::collection::vec(body(), PATHS.len()),
        any::<bool>(),
    )
        .prop_map(|(bodies, lost)| {
            let mut newest = Newest::default();
            for (path, body) in PATHS.iter().zip(bodies) {
                if let Some(body) = body {
                    newest.hear(answer(path, body));
                }
            }
            if lost {
                newest.lose();
            }
            newest
        })
}

/// A generated read, shown by the questions it asks.
#[derive(Clone)]
struct Generated(Read<u32>);

impl std::fmt::Debug for Generated {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_set()
            .entries(self.0.questions(&Newest::default()))
            .finish()
    }
}

fn reads() -> impl Strategy<Value = Generated> {
    prop_oneof![
        path().prop_map(|q| Generated(read(&q))),
        (path(), path())
            .prop_map(|(a, b)| Generated(read(&a).zip(read(&b)).map(|(a, b)| a.wrapping_add(b)))),
    ]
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
        prop_assert_eq!(read(&at(0)).map(id).stand(&n), read(&at(0)).stand(&n));
    }

    #[test]
    fn map_composes(n in newest()) {
        prop_assert_eq!(
            read(&at(0)).map(double).map(succ).stand(&n),
            read(&at(0)).map(double_then_succ).stand(&n)
        );
    }

    #[test]
    fn zip_associates(n in newest()) {
        let left = read(&at(0)).zip(read(&at(1))).zip(read(&at(2))).map(assoc);
        let right = read(&at(0)).zip(read(&at(1)).zip(read(&at(2))));
        prop_assert_eq!(left.stand(&n), right.stand(&n));
    }

    #[test]
    fn zip_commutes_with_map(n in newest()) {
        let mapped = read(&at(0)).map(double).zip(read(&at(1)).map(succ));
        let after = read(&at(0)).zip(read(&at(1))).map(both);
        prop_assert_eq!(mapped.stand(&n), after.stand(&n));
    }

    #[test]
    fn zip_waits_for_both(n in newest()) {
        let zipped = read(&at(0)).zip(read(&at(1))).stand(&n);
        let (a, b) = (read(&at(0)).stand(&n), read(&at(1)).stand(&n));
        prop_assert_eq!(zipped, a.both(&b).map(|(a, b)| (*a, *b)));
    }

    #[test]
    fn reading_hands_over_what_stands(n in newest(), q in path()) {
        prop_assert_eq!(
            read(&q).reading().stand(&n),
            Reading::Val { v: read(&q).stand(&n) }
        );
    }

    #[test]
    fn reading_asks_the_same_questions(r in reads()) {
        prop_assert_eq!(asks(&r.0.clone().reading()), asks(&r.0));
    }

    #[test]
    fn reading_is_not_loading_once_answered_or_refused(
        bodies in proptest::collection::vec(body(), PATHS.len()),
        lost in any::<bool>(),
        q in 0..PATHS.len(),
    ) {
        let mut n = Newest::default();
        for (path, body) in PATHS.iter().zip(&bodies) {
            if let Some(body) = body {
                n.hear(answer(path, body.clone()));
            }
        }
        if lost {
            n.lose();
        }
        let Reading::Val { v: own } = read(&at(q)).reading().stand(&n) else {
            return Err(TestCaseError::fail("a reading waits for nothing"));
        };
        prop_assert!((bodies[q].is_none() && !lost) == (own == Reading::Loading));
    }
}

fn asks<T: 'static>(read: &Read<T>) -> BTreeSet<String> {
    read.questions(&Newest::default())
}

/// The path the dependent question is asked at: the number the first answer gave.
struct Under(u32);

impl Question for Under {
    type Answer = u32;
    fn path(&self) -> String {
        format!("/under/{}", self.0)
    }
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "`read_after` hands the answer by reference"
)]
fn under(n: &u32) -> Under {
    Under(*n)
}

fn after() -> Read<u32> {
    read_after(read(&at(0)), under)
}

proptest! {
    #[test]
    fn a_read_asks_its_question(q in path()) {
        prop_assert_eq!(asks(&read(&q)), BTreeSet::from([q.0]));
    }

    #[test]
    fn map_keeps_the_questions(r in reads()) {
        prop_assert_eq!(asks(&r.0.clone().map(double)), asks(&r.0));
    }

    #[test]
    fn zip_asks_the_union(a in reads(), b in reads()) {
        prop_assert_eq!(
            asks(&a.0.clone().zip(b.0.clone())),
            asks(&a.0).union(&asks(&b.0)).cloned().collect::<BTreeSet<_>>()
        );
    }
}

#[test]
fn read_after_asks_the_dependent_question_once_the_first_is_answered() {
    let mut n = Newest::default();
    n.hear(answer("/a", b"7".to_vec()));
    assert_eq!(
        after().questions(&n),
        BTreeSet::from(["/a".to_owned(), "/under/7".to_owned()])
    );
    assert_eq!(after().stand(&n), Reading::Loading);
    n.hear(answer("/under/7", b"70".to_vec()));
    assert_eq!(after().stand(&n), Reading::Val { v: 70 });
}

proptest! {
    /// The questions of `read_after` hold the first read's and, whenever the first has a value, one more.
    #[test]
    fn read_after_widens_the_set_by_one_exactly_when_the_first_has_a_value(n in newest()) {
        let first = read(&at(0)).questions(&n);
        let all = after().questions(&n);
        prop_assert!(first.is_subset(&all));
        let has_value = matches!(read(&at(0)).stand(&n), Reading::Val { .. });
        prop_assert_eq!(all.len(), first.len() + usize::from(has_value));
    }

    #[test]
    fn read_after_stands_as_the_first_until_it_has_a_value(n in newest()) {
        match read(&at(0)).stand(&n) {
            Reading::Val { .. } => {}
            Reading::Loading => prop_assert_eq!(after().stand(&n), Reading::Loading),
            Reading::Error { e } => prop_assert_eq!(after().stand(&n), Reading::Error { e }),
        }
    }
}

/// A page of two reads with a head, drawn by a frame that says how the page stands.
struct Titled;

impl Defines for Titled {
    type T = (u32, u32);
    fn page() -> Page<(u32, u32)> {
        page(head("Ada's office"), read(&at(0)).zip(read(&at(1))), |_| {
            view! { P "shown" ["the body"] }
        })
    }
}

struct Says;

impl Frame for Says {
    type Data = ();
    fn draw(
        (): &(),
        head: Head<viewtree::reads::Again>,
        standing: Standing<Node<viewtree::reads::Again>>,
    ) -> Node<viewtree::reads::Again> {
        let label = match standing {
            Standing::Shown(_) => "[shown]",
            Standing::Behind { .. } => "[behind]",
            Standing::Loading => "[loading]",
            Standing::Refused { .. } => "[refused]",
        };
        el(Tag::Div)
            .child(view! { P "title" [head.title] })
            .child(view! { P "standing" [label] })
            .node()
    }
}

/// What the page is told, in any order.
fn msg() -> impl Strategy<Value = Msg> {
    prop_oneof![
        (0..PATHS.len(), body()).prop_map(|(i, body)| Msg::Took(answer(
            PATHS[i],
            body.unwrap_or_else(|| b"1".to_vec())
        ))),
        (0..PATHS.len()).prop_map(|i| Msg::Refused {
            path: PATHS[i].to_owned(),
            words: "no".to_owned()
        }),
        Just(Msg::Unreached),
        Just(Msg::Online),
        Just(Msg::Again),
    ]
}

/// The page as it opens.
fn opened<F: Frame<Data = ()>>() -> <Reads<Titled, F> as Program>::Model {
    <Reads<Titled, F> as Program>::init(()).0
}

/// The paths the page is listening to.
fn asked(model: &<Reads<Titled> as Program>::Model) -> BTreeSet<String> {
    <Reads<Titled> as Program>::subscriptions(model)
        .iter()
        .filter_map(|(_, source)| match source {
            Fetching::Get { path } => Some(path.clone()),
            Fetching::Wait => None,
        })
        .collect()
}

fn told_to(msgs: Vec<Msg>) -> <Reads<Titled> as Program>::Model {
    let mut model = opened::<Plain>();
    for msg in msgs {
        <Reads<Titled> as Program>::update(&mut model, msg);
    }
    model
}

proptest! {
    /// A refusal of one path changes neither how another path's answer stands nor whether it is asked. A path is refused
    /// only while it is asked, for the host drops what a source it no longer listens to says.
    #[test]
    fn a_refusal_touches_only_its_path(
        told in proptest::collection::vec(msg(), 0..12),
        which in any::<proptest::sample::Index>(),
    ) {
        let mut model = told_to(told);
        let listening: Vec<String> = asked(&model).into_iter().collect();
        if listening.is_empty() {
            return Ok(());
        }
        let refused = which.get(&listening);
        let others = |model: &<Reads<Titled> as Program>::Model| {
            Titled::page()
                .reads
                .questions(&model.0)
                .iter()
                .filter(|path| *path != refused)
                .map(|path| {
                    let stands = read(&At(path.clone())).stand(&model.0);
                    (path.clone(), stands, asked(model).contains(path))
                })
                .collect::<Vec<_>>()
        };
        let before = others(&model);
        <Reads<Titled> as Program>::update(&mut model, Msg::Refused {
            path: refused.clone(),
            words: "no".to_owned(),
        });
        prop_assert_eq!(others(&model), before);
    }

    /// The press asks every question, whatever the page had been told.
    #[test]
    fn again_leaves_every_question_asked(told in proptest::collection::vec(msg(), 0..12)) {
        let mut model = told_to(told);
        <Reads<Titled> as Program>::update(&mut model, Msg::Again);
        prop_assert_eq!(asked(&model), Titled::page().reads.questions(&model.0));
    }

    /// The library's frame draws the head in every standing: whatever the page has been told, in whatever order.
    #[test]
    fn the_head_is_drawn_in_every_standing(told in proptest::collection::vec(msg(), 0..12)) {
        let mut model = opened::<Plain>();
        for msg in told {
            <Reads<Titled> as Program>::update(&mut model, msg);
            let words = <Reads<Titled> as Program>::view(&model).words();
            prop_assert!(words.contains("Ada's office"), "{words}");
        }
    }

    /// A page is behind only after an answer was heard: before the first there is nothing to be behind.
    #[test]
    fn behind_is_never_shown_before_a_first_answer(told in proptest::collection::vec(msg(), 0..12)) {
        let mut model = opened::<Says>();
        let mut heard = false;
        for msg in told {
            heard |= matches!(msg, Msg::Took(_));
            <Reads<Titled, Says> as Program>::update(&mut model, msg);
            let words = <Reads<Titled, Says> as Program>::view(&model).words();
            prop_assert!(heard || !words.contains("[behind]"), "{words}");
        }
    }
}
