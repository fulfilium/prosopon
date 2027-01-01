//! The painter's laws, over generated views and a DOM kept as data (`Dom`), which applies
//! patches the way `web/src/painter/painter.ts` does:
//!
//! 1. A patch applied to the painted DOM equals a fresh draw of the new view.
//! 2. Painting a view again patches nothing.
//! 3. The bytes read back as the patches they print.
//! 4. Reordering keyed rows makes and removes nothing: every row keeps its node.
//! 5. An event is answered by the handler the current view put on that node.
//! 6. `Node::map` is a functor: mapping by the identity draws the lazy parts and changes nothing
//!    else, and mapping by `f` then by `g` is mapping by `g ∘ f`.
//! 7. A handler is its value beside its function: it calls one with the other, and two are equal when both are.
//!    One under `Node::map` is equal only to its own copies.
//! 8. Two views draw alike, as [`still`] asks of a row in view, exactly when painting one over the other patches
//!    nothing.
//!
//! 9. A finger is heard by the handler that stood where it landed, from its landing to its first end, also when
//!    that element is gone, and nothing else of it is heard.
//!
//! The generated views hold lazy parts too, so laws 1, 2 and 5 hold of a part kept whole.

use std::cell::Cell;

use proptest::prelude::*;
use viewtree::Attr::{Disabled, Value};
use viewtree::dom::{Dom, Shape, fresh};
use viewtree::node::{Element, Listener, Run};
use viewtree::node::{Handler, block, el, foreign, lazy, text};
use viewtree::patch::{self, ROOT};
use viewtree::{Finger, Moment, Node, On, Painter, Patch, Phase, Still, Tag, still, view};

type Msg = u8;

// The last four stand past the first twenty-eight codes, so the laws also run over the table's tags, the meter and a film.
const TAGS: [Tag; 8] = [
    Tag::Div,
    Tag::P,
    Tag::Section,
    Tag::Span,
    Tag::Table,
    Tag::Td,
    Tag::Meter,
    Tag::Video,
];
const CLASSES: [&str; 3] = ["a", "b", "c"];

fn words(n: u8) -> String {
    ["", "one", "two", "three"][usize::from(n % 4)].to_owned()
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "an input handler takes the field's words"
)]
fn input((): (), s: String) -> Msg {
    u8::try_from(s.len()).unwrap_or(u8::MAX)
}

/// A lazy part's drawing: an element with a click, or a lazy part of its own, so a kept part
/// keeps its handlers and a part can stand at the root of another.
#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "a lazy part's drawing borrows its value"
)]
fn drawn(n: &u8) -> Node<Msg> {
    match n % 3 {
        0 => lazy(drawn, n / 3 + 1),
        1 => view! { P "lazy" @click(*n) [words(*n)] },
        _ => view! { Span [words(*n), view! { Div "b" [words(n / 2)] }] },
    }
}

/// A generated view: elements of a few tags and classes, texts, foreign parts, Typst blocks, lazy
/// parts, and children by position or by key, each key drawn from a small set so that rows are
/// kept, moved and lost.
fn view() -> impl Strategy<Value = Node<Msg>> {
    let leaf = prop_oneof![
        (0u8..4).prop_map(|n| text(words(n))),
        (0u8..3, 0u8..3).prop_map(|(k, p)| foreign("card", format!("k{k}"), words(p))),
        (0u8..3, 0u8..4).prop_map(|(k, w)| block(format!("t v{k}"), words(w))),
        (0u8..9).prop_map(|n| lazy(drawn, n)),
    ];
    leaf.prop_recursive(4, 40, 6, |inner| {
        (
            0usize..TAGS.len(),
            proptest::option::of(0usize..3),
            proptest::option::of(0u8..3),
            any::<bool>(),
            any::<bool>(),
            prop_oneof![
                proptest::collection::vec(inner.clone(), 0..5).prop_map(Kids::Plain),
                proptest::collection::vec((0u8..6, inner), 0..6).prop_map(Kids::Keyed),
            ],
        )
            .prop_map(|(tag, class, click, typed, disabled, kids)| {
                let e = el(TAGS[tag]).set(viewtree::Attr::Disabled, disabled);
                let e = match class {
                    Some(c) => e.set(viewtree::Attr::Class, CLASSES[c]),
                    None => e,
                };
                let e = match click {
                    Some(m) => e.click(m),
                    None => e,
                };
                let e = if typed { e.input((), input) } else { e };
                match kids {
                    Kids::Plain(xs) => e.child(xs).node(),
                    Kids::Keyed(xs) => e
                        .rows(xs.into_iter().map(|(k, x)| (format!("r{k}"), x)))
                        .node(),
                }
            })
    })
}

#[derive(Debug, Clone)]
enum Kids {
    Plain(Vec<Node<Msg>>),
    Keyed(Vec<(u8, Node<Msg>)>),
}

/// The node and every node below it, lazy parts undrawn.
fn below(node: &Node<Msg>, out: &mut Vec<Node<Msg>>) {
    out.push(node.clone());
    if let Node::Element(element) = node {
        element.kids.nodes().for_each(|kid| below(kid, out));
    }
}

/// Views that two random ones seldom are next to `node`: it with one thing of its own changed, the same drawing put
/// another way, and, so that lazy parts and texts also meet it, two views of their own.
fn near(node: &Node<Msg>) -> Vec<Node<Msg>> {
    let mut out = vec![unfolded(node.clone()), lazy(drawn, 1), text("near")];
    let Node::Element(element) = node else {
        return out;
    };
    let mut changed = |change: &dyn Fn(&mut Element<Msg>)| {
        let mut element = element.clone();
        change(&mut element);
        out.push(Node::Element(element));
    };
    changed(&|e| e.tag = if e.tag == Tag::Div { Tag::P } else { Tag::Div });
    changed(&|e| e.attrs.clear());
    changed(&|e| e.attrs.reverse());
    changed(&|e| {
        e.attrs.retain(|(a, _)| *a != Value);
        e.attrs.push((Value, "near".to_owned()));
    });
    changed(&|e| e.on.clear());
    changed(&|e| e.on.reverse());
    changed(&|e| {
        if e.on.iter().all(|l| l.on() != On::Click) {
            e.on.push(Listener::Click(0));
        }
    });
    let keys: Vec<String> = match &element.kids {
        viewtree::node::Kids::Plain(_) => Vec::new(),
        viewtree::node::Kids::Keyed(_, run) => run.keys().map(str::to_owned).collect(),
    };
    let rows: Vec<(String, Node<Msg>)> = keys
        .into_iter()
        .zip(element.kids.nodes().cloned())
        .collect();
    let nodes: Vec<Node<Msg>> = element.kids.nodes().cloned().collect();
    let rows_again = rows.clone();
    // The same kids by position and by key, one fewer, turned round, and under other keys.
    let by_key = |rows: Vec<(String, Node<Msg>)>| {
        viewtree::node::Kids::Keyed(viewtree::node::Keying::Rows, Run::new(rows))
    };
    let mut kids = vec![
        viewtree::node::Kids::Plain(nodes.clone()),
        viewtree::node::Kids::Plain(nodes.iter().skip(1).cloned().collect()),
        viewtree::node::Kids::Plain(nodes.iter().rev().cloned().collect()),
        by_key(rows.clone()),
        by_key(rows.iter().skip(1).cloned().collect()),
        by_key(rows.iter().rev().cloned().collect()),
        by_key(
            rows.into_iter()
                .map(|(k, x)| (format!("{k}'"), x))
                .collect(),
        ),
    ];
    // One row drawn otherwise, every key as it was.
    for at in 0..rows_again.len() {
        let mut one = rows_again.clone();
        one[at].1 = text("near");
        kids.push(by_key(one));
    }
    for kids in kids.drain(..) {
        let mut element = element.clone();
        element.kids = kids;
        out.push(Node::Element(element));
    }
    out
}

/// Whether [`still`] takes `now` over `was`, each the one row of a list, in view.
fn taken(was: &Node<Msg>, now: &Node<Msg>) -> bool {
    let page = |row: &Node<Msg>| {
        el::<Msg>(Tag::Ul)
            .rows([("r".to_owned(), row.clone())])
            .node()
    };
    // The list is drawn first and its row next, each with the next id.
    let (painter, _) = Painter::start(page(was));
    let window = painter.window(None, &[ROOT + 2]);
    assert_eq!(window.paths(), [["r".to_owned()]]);
    still(&page(was), &page(now), &window) == Still::Taken
}

/// The view with every lazy part replaced by its drawing.
fn unfolded<M: Clone + 'static>(node: Node<M>) -> Node<M> {
    match node {
        Node::Lazy(lazy) => unfolded(lazy.draw()),
        Node::Element(element) => {
            let Element {
                id,
                tag,
                attrs,
                on,
                kids,
            } = *element;
            Node::Element(Box::new(Element {
                id,
                tag,
                attrs,
                on,
                kids: kids.map(unfolded),
            }))
        }
        Node::Text(..) | Node::Foreign(..) | Node::Block(..) => node,
    }
}

fn plus(a: u8, b: u8) -> Msg {
    a.wrapping_add(b)
}

fn times(a: u8, b: u8) -> Msg {
    a.wrapping_mul(b)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    /// Law 7.
    #[test]
    fn a_handler_is_its_value_beside_its_function(d in 0..4u8, e in 0..4u8, x: u8, f: bool, g: bool) {
        let code = |plain: bool| if plain { plus as fn(u8, u8) -> Msg } else { times };
        let (one, two) = (Handler::new(d, code(f)), Handler::new(e, code(g)));
        prop_assert_eq!(one.call(x), code(f)(d, x));
        prop_assert_eq!(one == two, d == e && f == g);
        prop_assert!(Handler::new(u16::from(d), |d, x: u8| plus(d.to_le_bytes()[0], x)) != one);
    }

    /// Law 6, compared by the printed tree and by what each listener answers.
    #[test]
    fn map_is_a_functor(v in view()) {
        let heard = |n: &Node<Msg>| (format!("{n:?}"), n.answers("two"), n.answers("Enter"));
        let same = |a: &Node<Msg>, b: &Node<Msg>| heard(a) == heard(b);
        prop_assert!(same(&v.clone().map(|m| m), &unfolded(v.clone())));
        let (f, g) = (|m: Msg| m.wrapping_mul(3), |m: Msg| m ^ 5);
        prop_assert!(same(&v.clone().map(f).map(g), &v.map(move |m| g(f(m)))));
    }

    /// Law 8, over every pair of the nodes two views hold, and each against its neighbours, since two whole views are
    /// seldom alike.
    #[test]
    fn views_draw_alike_exactly_when_painting_patches_nothing(a in view(), b in view()) {
        let mut nodes = Vec::new();
        below(&a, &mut nodes);
        below(&b, &mut nodes);
        for was in &nodes {
            for now in nodes.iter().cloned().chain(near(was)) {
                let patches = Painter::start(was.clone()).0.paint(now.clone());
                prop_assert_eq!(taken(was, &now), patches.is_empty(), "{:?} then {:?}", was, now);
            }
        }
    }

    /// Law 1, over a run of views walked there and back, so a view returns after another was
    /// painted over it: after each, the patched DOM is the fresh draw of that view.
    #[test]
    fn a_patch_applied_equals_a_fresh_draw(first in view(), views in proptest::collection::vec(view(), 0..5)) {
        let (mut painter, ps) = Painter::start(first.clone());
        let mut dom = Dom::default();
        dom.apply(&ps);
        let back = views.iter().rev().skip(1).cloned().chain([first]);
        for v in views.clone().into_iter().chain(back) {
            dom.apply(&painter.paint(v.clone()));
            prop_assert_eq!(dom.page(), fresh(&v));
        }
    }

    /// Law 2: a view painted twice patches nothing the second time.
    #[test]
    fn painting_a_view_again_patches_nothing(a in view(), b in view()) {
        let (mut painter, _) = Painter::start(a);
        painter.paint(b.clone());
        prop_assert_eq!(painter.paint(b), Vec::<Patch>::new());
    }

    /// Law 3: the bytes are the patches.
    #[test]
    fn the_bytes_read_back_as_the_patches(a in view(), b in view()) {
        let (mut painter, first) = Painter::start(a);
        for ps in [first, painter.paint(b)] {
            prop_assert_eq!(patch::decode(&patch::encode(&ps)), Ok(ps));
        }
    }

    /// Law 5: whatever was painted before, a node's event is its current handler's message.
    #[test]
    fn an_event_is_answered_by_the_current_view(a in view(), b in view()) {
        let (mut painter, first) = Painter::start(a);
        let mut dom = Dom::default();
        dom.apply(&first);
        dom.apply(&painter.paint(b));
        let mut ids = Vec::new();
        dom.ids(ROOT, &mut ids);
        for id in ids {
            if let Shape::Element { on, .. } = &dom.nodes[&id] {
                prop_assert_eq!(painter.message(id, On::Click, String::new()).is_some(), on.contains(&On::Click.code()));
                prop_assert_eq!(painter.message(id, On::Input, "four".to_owned()).is_some(), on.contains(&On::Input.code()));
                if on.contains(&On::Input.code()) {
                    prop_assert_eq!(painter.message(id, On::Input, "four".to_owned()), Some(4));
                }
            }
        }
    }
}

/// What a region under law 9 says: which it is, and which finger did what.
fn told(region: u8, finger: Finger) -> Msg {
    region * 64 + u8::try_from(finger.id).expect("a small id") * 4 + finger.phase as u8
}

/// The regions that `drawn` names, each a row of its own.
fn regions(drawn: &[u8]) -> Node<Msg> {
    el::<Msg>(Tag::Div)
        .rows(
            drawn
                .iter()
                .map(|&r| (r.to_string(), el::<Msg>(Tag::P).fingers(r, told).node())),
        )
        .node()
}

#[derive(Debug, Clone)]
enum Happens {
    Draw(Vec<u8>),
    Finger(u8, u32, Phase),
}

fn happens() -> impl Strategy<Value = Happens> {
    let phase = prop_oneof![
        Just(Phase::Landed),
        Just(Phase::Moved),
        Just(Phase::Lifted),
        Just(Phase::Lost)
    ];
    prop_oneof![
        1 => proptest::sample::subsequence(vec![0u8, 1, 2], 0..=3).prop_map(Happens::Draw),
        5 => (0u8..3, 0u32..3, phase).prop_map(|(r, f, p)| Happens::Finger(r, f, p)),
    ]
}

proptest! {
    #[test]
    fn a_finger_is_heard_where_it_landed_until_it_ends(script in prop::collection::vec(happens(), 0..40)) {
        let mut drawn = vec![0, 1, 2];
        let (mut painter, first) = Painter::start(regions(&drawn));
        let mut dom = Dom::default();
        dom.apply(&first);
        // The node of each region that has been drawn, and where each finger that is down landed.
        let mut nodes = std::collections::BTreeMap::new();
        let mut down = std::collections::BTreeMap::new();
        for happens in script {
            let mut ids = Vec::new();
            dom.ids(ROOT, &mut ids);
            let at = ids.into_iter().filter(|id| matches!(&dom.nodes[id], Shape::Element { on, .. } if on.contains(&On::Fingers.code())));
            nodes.extend(drawn.iter().copied().zip(at));
            match happens {
                Happens::Draw(next) => {
                    dom.apply(&painter.paint(regions(&next)));
                    drawn = next;
                }
                Happens::Finger(region, id, phase) => {
                    let finger = Finger { id, phase, x: 0, y: 0, wide: 1, high: 1, moment: Moment(0) };
                    let node = nodes.get(&region).copied().unwrap_or(ROOT);
                    let hears = match phase {
                        Phase::Landed => (!down.contains_key(&id) && drawn.contains(&region)).then(|| *down.entry(id).or_insert(region)),
                        Phase::Moved => down.get(&id).copied(),
                        Phase::Lifted | Phase::Lost => down.remove(&id),
                    };
                    prop_assert_eq!(painter.hear(node, On::Fingers, finger.print()), hears.map(|region| told(region, finger)));
                }
            }
        }
    }
}

fn row(k: usize) -> (String, Node<Msg>) {
    (format!("row{k}"), view! { P "row" [format!("row {k}")] })
}

/// Law 4: any permutation of keyed rows moves nodes and makes or removes none, and moves no
/// more rows than are out of their relative order.
#[test]
fn reordering_keyed_rows_keeps_every_node() {
    let order = [3usize, 0, 4, 1, 2, 5, 7, 6];
    let list = |ks: &[usize]| el::<Msg>(Tag::Div).rows(ks.iter().map(|&k| row(k))).node();
    let (mut painter, _) = Painter::start(list(&[0, 1, 2, 3, 4, 5, 6, 7]));
    let ps = painter.paint(list(&order));
    assert!(ps.iter().all(|p| matches!(p, Patch::Move { .. })), "{ps:?}");
    // 0 1 2 5 6 (or 7) stay in order: three rows move.
    assert_eq!(ps.len(), 3, "{ps:?}");
}

/// A host that places keyed nodes itself keeps exactly the rows the painter keeps: of the keys in
/// both lists, those of a longest run in the same order, named by their places in the new list.
#[test]
fn stays_names_the_rows_the_painter_keeps() {
    let keys = |s: &str| s.split(' ').map(str::to_owned).collect::<Vec<_>>();
    assert_eq!(
        viewtree::stays(&keys("a b c d e"), &keys("e a b c d")),
        [1, 2, 3, 4]
    );
    assert_eq!(viewtree::stays(&keys("a b c"), &keys("a x c")), [0, 2]);
    assert_eq!(
        viewtree::stays(&keys("a b"), &keys("c d")),
        Vec::<usize>::new()
    );
}

/// One keystroke in a field of a page of 200 rows changes one attribute: the patch is a few
/// bytes whatever the page's size.
#[test]
fn a_keystroke_patches_what_it_changed() {
    let page = |typed: &str| -> Node<Msg> {
        view! { Div [
            view! { Div => (0..200).map(row) },
            view! { Input {Value => typed} @input((), input) },
            view! { Button {Disabled => typed.is_empty()} },
        ] }
    };
    let (mut painter, _) = Painter::start(page(""));
    let ps = painter.paint(page("B"));
    assert_eq!(ps.len(), 2, "{ps:?}");
    assert!(patch::encode(&ps).len() < 24);
}

thread_local! {
    static DRAWS: Cell<usize> = const { Cell::new(0) };
}

fn counted(k: &(usize, u8)) -> Node<Msg> {
    DRAWS.with(|d| d.set(d.get() + 1));
    view! { P "row" @click(k.1) [format!("row {} at {}", k.0, k.1)] }
}

/// A lazy row whose value is unchanged is neither drawn nor compared: a page of 200 rows with
/// one changed draws one row and patches only it.
#[test]
fn an_unchanged_lazy_part_is_not_drawn_again() {
    let page = |changed: u8| -> Node<Msg> {
        el::<Msg>(Tag::Div)
            .rows((0..200).map(|k| {
                let v = if k == 7 { changed } else { 0 };
                (format!("row{k}"), lazy(counted, (k, v)))
            }))
            .node()
    };
    let (mut painter, _) = Painter::start(page(0));
    DRAWS.with(|d| d.set(0));
    let ps = painter.paint(page(1));
    assert_eq!(DRAWS.with(Cell::get), 1);
    assert_eq!(ps.len(), 1, "{ps:?}");
    assert!(painter.paint(page(1)).is_empty());
    assert_eq!(DRAWS.with(Cell::get), 1);
}

/// A painter reads a tag or an event by its code as an index into `patch::typescript`'s tables.
#[test]
fn each_tag_and_event_stands_at_its_code() {
    for (i, t) in Tag::ALL.iter().enumerate() {
        assert_eq!(usize::from(t.code()), i, "{}", t.name());
    }
    for (i, o) in On::ALL.iter().enumerate() {
        assert_eq!(usize::from(o.code()), i, "{}", o.dom());
    }
}
