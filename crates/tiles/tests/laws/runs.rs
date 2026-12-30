//! Generated well-formed desks, runs of acts, measures (zeros and `u32::MAX` among them), and
//! viewports from 0 px to a 2,560 px desktop.

use std::num::NonZeroU8;

use proptest::prelude::*;
use tiles::{
    Act, Axis, Beside, Desk, Dir, Id, Leaf, Measures, Pane, Panes, Path, Place, Policy, Pull, Px,
    Saved, Tree, Viewport, act, arrange, load,
};

use super::check::other;
use super::page::{Kind, MEASURES, Pg, pg};

pub fn page() -> impl Strategy<Value = Pg> {
    (
        prop_oneof![
            Just(Kind::List),
            Just(Kind::Column),
            Just(Kind::Side),
            Just(Kind::Slide)
        ],
        0u8..4,
    )
        .prop_map(|(k, n)| pg(k, n))
}

fn axis() -> impl Strategy<Value = Axis> {
    prop_oneof![Just(Axis::Across), Just(Axis::Down)]
}

/// A pane before its lines are placed: each pane of a row, and each page of a path, has a part of
/// it as large as its number beside the others', none where that is zero.
#[derive(Debug, Clone)]
pub enum Sketch {
    Path(Vec<(u16, Pg)>, usize),
    Row(Vec<(u16, Sketch)>, usize),
}

/// The part of the whole a pane has: from and to, in parts.
type Room = (u16, u16);

/// The room of each of `parts` in `along`, and the line before it.
fn rooms<T>(parts: Vec<(u16, T)>, along: Room) -> Vec<(Place, Room, T)> {
    let total: u32 = parts.iter().map(|(w, _)| u32::from(*w)).sum();
    let (mut before, mut from) = (0, along.0);
    let mut out = Vec::new();
    for (weight, part) in parts {
        before += u32::from(weight);
        let length = u32::from(along.1 - along.0) * before / total.max(1);
        let to = along.0 + u16::try_from(length).expect("a part of the room");
        let line = Place::at(from).expect("inside the whole");
        out.push((line, (from, to), part));
        from = to;
    }
    out
}

fn panes<T>(parts: Vec<(Place, T)>, at: usize) -> Panes<T> {
    let mut parts = parts.into_iter();
    let (_, first) = parts.next().expect("a row is sketched with panes");
    let second = parts.next().expect("a row is sketched with two panes");
    Panes::new(first, second, parts.collect(), at)
}

impl Sketch {
    pub fn tree(self, axis: Axis) -> Tree<Pg> {
        let whole = (0, Place::PARTS);
        match self.pane(axis, whole, whole) {
            Pane::Path(p) => Tree::Path(p),
            Pane::Cross(row) => Tree::Row(axis, *row),
        }
    }

    /// `along` is the room on `axis`, the one its row runs along, and `cross` on the other.
    fn pane(self, axis: Axis, along: Room, cross: Room) -> Pane<Pg> {
        match self {
            Sketch::Path(pages, at) => {
                let across = match axis {
                    Axis::Across => along,
                    Axis::Down => cross,
                };
                Pane::Path(path(pages, at, across))
            }
            Sketch::Row(parts, at) => {
                let placed = rooms(parts, along)
                    .into_iter()
                    .map(|(line, room, sketch)| (line, sketch.pane(other(axis), cross, room)))
                    .collect();
                Pane::Cross(Box::new(panes(placed, at)))
            }
        }
    }

    /// The sketch with the first page of each path the next of `apps`.
    fn named(self, apps: &mut impl Iterator<Item = Pg>) -> Sketch {
        match self {
            Sketch::Path(pages, at) => {
                let app = apps.next().expect("an application for each pane");
                let (pages, at) = from(app, pages, at);
                Sketch::Path(pages, at)
            }
            Sketch::Row(parts, at) => {
                let named = parts.into_iter().map(|(w, part)| (w, part.named(apps)));
                Sketch::Row(named.collect(), at)
            }
        }
    }
}

fn path(pages: Vec<(u16, Pg)>, at: usize, across: Room) -> Path<Pg> {
    match pages.as_slice() {
        [(_, page)] => Path::One(page.clone()),
        _ => {
            let placed = rooms(pages, across);
            Path::Row(panes(
                placed
                    .into_iter()
                    .map(|(line, _, page)| (line, page))
                    .collect(),
                at,
            ))
        }
    }
}

/// The path of `app` through `pages`, each once; the first of them gives its weight to `app`.
fn from(app: Pg, pages: Vec<(u16, Pg)>, at: usize) -> (Vec<(u16, Pg)>, usize) {
    let mut out: Vec<(u16, Pg)> = Vec::new();
    let pages = pages.into_iter().enumerate();
    for (i, (weight, page)) in pages {
        let page = if i == 0 { app.clone() } else { page };
        if out.iter().all(|(_, p)| *p != page) {
            out.push((weight, page));
        }
    }
    let at = at.min(out.len() - 1);
    (out, at)
}

/// How large a pane is beside the others: one to twelve mostly, nothing sometimes.
fn weight() -> impl Strategy<Value = u16> {
    prop_oneof![8 => 1u16..=12, 1 => Just(0), 1 => 13u16..=2000]
}

/// The pages of a path of `most` or fewer.
fn pages(most: usize) -> impl Strategy<Value = (Vec<(u16, Pg)>, usize)> {
    (1..=most).prop_flat_map(|n| (prop::collection::vec((weight(), page()), n), 0..n))
}

/// At most `budget` panes, rows of two panes or more, any depth that allows, each with a path of at
/// most `most` pages.
fn sketch(budget: usize, most: usize) -> BoxedStrategy<Sketch> {
    let path = pages(most).prop_map(|(pages, at)| Sketch::Path(pages, at));
    if budget < 2 {
        return path.boxed();
    }
    let row = (2..=budget).prop_flat_map(move |k| {
        let parts: Vec<_> = (0..k)
            .map(|i| budget / k + usize::from(i < budget % k))
            .map(|b| (weight(), sketch(b, most)))
            .collect();
        (parts, 0..k).prop_map(|(parts, at)| Sketch::Row(parts, at))
    });
    prop_oneof![1 => path, 2 => row].boxed()
}

/// The default policy mostly; a bound of one to six and either rule beside it otherwise.
pub fn policy() -> impl Strategy<Value = Policy> {
    let beside = prop_oneof![Just(Beside::Replace), Just(Beside::Insert)];
    let more = (1u8..=6).prop_map(|n| NonZeroU8::new(n).expect("one to six"));
    prop_oneof![
        1 => Just(Policy::default()),
        2 => (more, beside).prop_map(|(more, beside)| {
            Policy::default().with_more(more).with_beside(beside)
        }),
    ]
}

/// The most pages a path holds under the policy, and the most panes a desk holds.
pub fn bound(policy: Policy) -> usize {
    1 + usize::from(policy.more().get())
}

/// Every application there is: each of the pages that nothing opens.
fn applications() -> Vec<Pg> {
    let lists = (0..6).map(|n| pg(Kind::List, n));
    lists
        .chain([pg(Kind::Side, 0), pg(Kind::Slide, 0)])
        .collect()
}

/// What a run starts from: a desk kept as data, and the policy it grows by.
pub type Start = (Saved<Pg>, Policy);

/// A desk of any panes and any paths the policy allows, and up to three applications kept that no
/// pane shows.
pub fn start() -> impl Strategy<Value = Start> {
    policy().prop_flat_map(|policy| {
        let most = bound(policy);
        (
            axis(),
            sketch(most.min(5), most),
            Just(applications()).prop_shuffle(),
            prop::collection::vec(pages(most), 0..=3),
        )
            .prop_map(move |(axis, sketch, apps, kept)| {
                let mut apps = apps.into_iter();
                let panes = sketch.named(&mut apps).tree(axis);
                let left = kept.into_iter().zip(apps).map(|((pages, at), app)| {
                    let (pages, at) = from(app, pages, at);
                    path(pages, at, (0, Place::PARTS))
                });
                let saved = Saved {
                    panes,
                    left: left.collect(),
                    habits: Vec::new(),
                };
                (saved, policy)
            })
    })
}

/// A new desk with nothing on it but the first page of `list/0`.
pub fn bare(policy: Policy) -> Desk<Pg> {
    Desk::new(&pg(Kind::List, 0), policy)
}

pub fn desk((saved, policy): &Start) -> Desk<Pg> {
    load(saved, &bare(*policy)).expect("the generated desk is well formed")
}

pub fn viewport() -> impl Strategy<Value = Viewport> {
    let v = |w, h| Viewport { w: Px(w), h: Px(h) };
    prop_oneof![
        1 => (0u32..=320, 0u32..=600).prop_map(move |(w, h)| v(w, h)),
        3 => (320u32..=480, 560u32..=932).prop_map(move |(w, h)| v(w, h)),
        2 => (560u32..=932, 320u32..=480).prop_map(move |(w, h)| v(w, h)),
        2 => (744u32..=1024, 1024u32..=1366).prop_map(move |(w, h)| v(w, h)),
        2 => (1024u32..=1366, 744u32..=1024).prop_map(move |(w, h)| v(w, h)),
        3 => (1024u32..=2560, 600u32..=1600).prop_map(move |(w, h)| v(w, h)),
    ]
}

/// The application's measures mostly; any of them zero or `u32::MAX` sometimes.
pub fn measures() -> impl Strategy<Value = Measures> {
    let one =
        |usual: u32| prop_oneof![8 => Just(Px(usual)), 1 => Just(Px(0)), 1 => Just(Px(u32::MAX))];
    prop_oneof![
        3 => Just(MEASURES),
        1 => (one(24), one(44), one(72), one(320)).prop_map(|(divider, row, crumb, tall)| {
            Measures { divider, row, crumb, tall }
        }),
    ]
}

/// An act, with `Focus`, `Leave` and `Put` naming a page by its place among those on the panes.
#[derive(Debug, Clone)]
pub enum Step {
    Link(Pg),
    Open(Pg),
    Beside(Pg),
    Close,
    Leave(prop::sample::Index),
    Focus(prop::sample::Index),
    Move(Dir),
    /// The pane of the page at the first index put beside that of the page at the second.
    Put(prop::sample::Index, prop::sample::Index, Dir),
    /// The line between the page at the index and the one after it, put at a place; after the last
    /// there is none, and nothing changes.
    Slide(prop::sample::Index, Place),
    /// What a person does with a divider of the last picture.
    Pull(prop::sample::Index, Pull),
}

pub fn dir() -> impl Strategy<Value = Dir> + Clone {
    prop_oneof![
        Just(Dir::Left),
        Just(Dir::Right),
        Just(Dir::Up),
        Just(Dir::Down)
    ]
}

pub fn place() -> impl Strategy<Value = Place> {
    (0..=Place::PARTS).prop_map(|p| Place::at(p).expect("no more than the whole"))
}

/// Mostly a drag, to anywhere on a desktop.
pub fn pull() -> impl Strategy<Value = Pull> {
    prop_oneof![
        5 => (0u32..2600).prop_map(|x| Pull::To(Px(x))),
        1 => Just(Pull::Back),
        1 => Just(Pull::On),
        1 => Just(Pull::Start),
        1 => Just(Pull::End),
        1 => Just(Pull::Round),
    ]
}

pub fn step() -> BoxedStrategy<Step> {
    prop_oneof![
        4 => page().prop_map(Step::Link),
        2 => page().prop_map(Step::Open),
        2 => page().prop_map(Step::Beside),
        1 => Just(Step::Close),
        1 => any::<prop::sample::Index>().prop_map(Step::Leave),
        2 => any::<prop::sample::Index>().prop_map(Step::Focus),
        2 => dir().prop_map(Step::Move),
        2 => (any::<prop::sample::Index>(), any::<prop::sample::Index>(), dir()).prop_map(|(i, j, d)| Step::Put(i, j, d)),
        1 => (any::<prop::sample::Index>(), place()).prop_map(|(i, p)| Step::Slide(i, p)),
        3 => (any::<prop::sample::Index>(), pull()).prop_map(|(i, p)| Step::Pull(i, p)),
    ].boxed()
}

/// The pages on the panes, in order.
pub fn ids(desk: &Desk<Pg>) -> Vec<Id> {
    desk.panes().leaves().into_iter().map(Leaf::id).collect()
}

/// The act that `step` is on `desk` seen at `at`; none where it pulls a divider that is not there,
/// or leaves it where it is.
pub fn made(desk: &Desk<Pg>, at: Viewport, step: &Step) -> Option<Act<Pg>> {
    let ids = ids(desk);
    let id = |i: &prop::sample::Index| ids[i.index(ids.len())];
    Some(match step {
        Step::Link(p) => Act::Link(p.clone()),
        Step::Open(p) => Act::Open(p.clone()),
        Step::Beside(p) => Act::Beside(p.clone()),
        Step::Close => Act::Close,
        Step::Leave(i) => Act::Leave(id(i)),
        Step::Focus(i) => Act::Focus(id(i)),
        Step::Move(d) => Act::Move(*d),
        Step::Put(i, j, edge) => Act::Put {
            leaf: id(i),
            beside: id(j),
            edge: *edge,
        },
        Step::Slide(i, to) => {
            let k = i.index(ids.len());
            Act::Slide {
                before: ids[k],
                after: ids[(k + 1) % ids.len()],
                to: *to,
                others: Vec::new(),
            }
        }
        Step::Pull(i, pull) => {
            let dividers = arrange(desk, at, &MEASURES).dividers;
            let divider = dividers.get(i.index(dividers.len().max(1)))?;
            divider.pulled(*pull)?
        }
    })
}

/// A run: a desk, the measures, then acts, each with the viewport the person saw after it.
pub type Run = (Start, Measures, Viewport, Vec<(Step, Viewport)>);

pub fn run() -> impl Strategy<Value = Run> {
    (
        start(),
        measures(),
        viewport(),
        prop::collection::vec((step(), viewport()), 0..14),
    )
}

/// A state before an act, the act, the state after it, and the viewport it was seen on.
pub type State = (Desk<Pg>, Option<Act<Pg>>, Desk<Pg>, Viewport);

/// Every state of the run with the viewport it was seen on, and the act that led to it.
pub fn states(start: &Start, first: Viewport, steps: &[(Step, Viewport)]) -> Vec<State> {
    let start = desk(start);
    let mut out = vec![(start.clone(), None, start.clone(), first)];
    let mut now = start;
    let mut seen = first;
    for (s, at) in steps {
        let a = made(&now, seen, s);
        let next = match &a {
            Some(a) => act(now.clone(), a.clone()),
            None => now.clone(),
        };
        out.push((now, a, next.clone(), *at));
        (now, seen) = (next, *at);
    }
    out
}
