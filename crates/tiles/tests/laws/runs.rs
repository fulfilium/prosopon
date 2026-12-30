//! Generated well-formed homes, runs of acts, measures (zeros and `u32::MAX` among them), and
//! viewports from 0 px to a 2,560 px desktop.

use std::num::NonZeroU8;

use proptest::prelude::*;
use tiles::{
    Act, Axis, Beside, Dir, Id, Leaf, Measures, Pane, Panes, Place, Policy, Pull, Px, RootRow,
    Tabs, Tiles, Tree, Viewport, act, arrange, follow,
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

fn free() -> impl Strategy<Value = Pg> {
    (
        prop_oneof![Just(Kind::List), Just(Kind::Column), Just(Kind::Slide)],
        0u8..4,
    )
        .prop_map(|(k, n)| pg(k, n))
}

fn axis() -> impl Strategy<Value = Axis> {
    prop_oneof![Just(Axis::Across), Just(Axis::Down)]
}

/// A pane before its lines are placed: each pane of a row has a part of the row as large as its
/// number beside the others', none where that is zero.
#[derive(Debug, Clone)]
pub enum Sketch {
    Leaf(Pg),
    Row(Vec<(u16, Sketch)>, usize),
}

/// The part of the whole a pane has: from and to, in parts.
type Room = (u16, u16);

impl Sketch {
    pub fn tree(self, axis: Axis) -> Tree<Pg> {
        let whole = (0, Place::PARTS);
        match self.pane(axis, whole, whole) {
            Pane::Leaf(p) => Tree::Leaf(p),
            Pane::Cross(row) => Tree::Row(axis, *row),
        }
    }

    /// `along` is the room on `axis`, the one its row runs along, and `cross` on the other.
    fn pane(self, axis: Axis, along: Room, cross: Room) -> Pane<Pg> {
        let (panes, at) = match self {
            Sketch::Leaf(p) => return Pane::Leaf(p),
            Sketch::Row(panes, at) => (panes, at),
        };
        let total: u32 = panes.iter().map(|(w, _)| u32::from(*w)).sum();
        let (mut before, mut from) = (0, along.0);
        let mut placed = Vec::new();
        for (weight, sketch) in panes {
            before += u32::from(weight);
            let length = u32::from(along.1 - along.0) * before / total.max(1);
            let to = along.0 + u16::try_from(length).expect("a part of the room");
            let line = Place::at(from).expect("inside the whole");
            placed.push((line, sketch.pane(other(axis), cross, (from, to))));
            from = to;
        }
        let mut placed = placed.into_iter();
        let (_, first) = placed.next().expect("a row is sketched with panes");
        let second = placed.next().expect("a row is sketched with two panes");
        Pane::Cross(Box::new(Panes::new(first, second, placed.collect(), at)))
    }

    /// The sketch with its end, the last leaf through the last panes, made pinned.
    fn pinned_end(self, n: u8) -> Sketch {
        match self {
            Sketch::Leaf(_) => Sketch::Leaf(pg(Kind::Side, n)),
            Sketch::Row(mut panes, at) => {
                let (weight, end) = panes.pop().expect("a row is sketched with panes");
                panes.push((weight, end.pinned_end(n)));
                Sketch::Row(panes, at)
            }
        }
    }
}

/// How large a pane is beside the others: one to twelve mostly, nothing sometimes.
fn weight() -> impl Strategy<Value = u16> {
    prop_oneof![8 => 1u16..=12, 1 => Just(0), 1 => 13u16..=2000]
}

/// A workspace of at most `budget` free leaves, rows of two panes or more, any depth that allows.
fn workspace(budget: usize) -> BoxedStrategy<Sketch> {
    let leaf = free().prop_map(Sketch::Leaf);
    if budget < 2 {
        return leaf.boxed();
    }
    let row = (2..=budget).prop_flat_map(move |k| {
        let panes: Vec<_> = (0..k)
            .map(|i| budget / k + usize::from(i < budget % k))
            .map(|b| (weight(), workspace(b)))
            .collect();
        (panes, 0..k).prop_map(|(panes, at)| Sketch::Row(panes, at))
    });
    prop_oneof![1 => leaf, 2 => row].boxed()
}

/// The default policy mostly; a bound of one to eight and either rule beside it otherwise.
pub fn policy() -> impl Strategy<Value = Policy> {
    let beside = prop_oneof![Just(Beside::Replace), Just(Beside::Insert)];
    let most = (1u8..=8).prop_map(|n| NonZeroU8::new(n).expect("one to eight"));
    prop_oneof![
        1 => Just(Policy::default()),
        2 => (most, beside).prop_map(|(most, beside)| {
            Policy::default().with_most(most).with_beside(beside)
        }),
    ]
}

/// A home and the policy its tiles grow by.
pub type Home = (Tabs<Tree<Pg>>, Policy);

/// One to six workspaces of at most the policy's `most` tiles, a pinned end in some.
pub fn home() -> impl Strategy<Value = Home> {
    policy().prop_flat_map(move |policy| {
        let one = (
            axis(),
            workspace(usize::from(policy.most().get())),
            proptest::option::weighted(0.3, 0u8..4),
        )
            .prop_map(|(axis, sketch, pin)| {
                let sketch = match pin {
                    Some(n) => sketch.pinned_end(n),
                    None => sketch,
                };
                sketch.tree(axis)
            });
        let all = prop::collection::vec(one, 1..7).prop_map(named_apart);
        (all, any::<prop::sample::Index>())
            .prop_map(move |(all, at)| (tabs(all, |n| at.index(n)), policy))
    })
}

/// The workspaces, focused on the one `at` picks of their number.
pub fn tabs<T>(all: Vec<T>, at: impl FnOnce(usize) -> usize) -> Tabs<T> {
    let at = at(all.len());
    let mut all = all.into_iter();
    let first = all.next().expect("a home has a workspace");
    Tabs::new(first, all.collect(), at)
}

/// The workspaces but for each one declared with a page an earlier one has.
pub fn named_apart(all: Vec<Tree<Pg>>) -> Vec<Tree<Pg>> {
    let mut names = Vec::new();
    all.into_iter()
        .filter(|tree| {
            let name = tree.focused().clone();
            let new = !names.contains(&name);
            names.push(name);
            new
        })
        .collect()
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
        1 => (one(24), one(44), one(72), one(320), root_row()).prop_map(|(divider, row, crumb, tall, root_row)| {
            Measures { divider, row, crumb, tall, root_row }
        }),
    ]
}

fn root_row() -> impl Strategy<Value = RootRow> {
    prop_oneof![
        1 => Just(RootRow::Top),
        4 => prop_oneof![8 => Just(Px(992)), 1 => Just(Px(0)), 1 => Just(Px(u32::MAX))].prop_map(RootRow::FootUnder),
    ]
}

/// An act, with `Focus` naming a leaf by its place among the tree's leaves.
#[derive(Debug, Clone)]
pub enum Step {
    Open(Pg),
    Follow(Pg),
    Below(Pg),
    Close,
    Focus(prop::sample::Index),
    Move(Dir),
    /// The leaf at the first index put beside the leaf at the second.
    Put(prop::sample::Index, prop::sample::Index, Dir),
    /// The line between the leaf at the index and the one after it in the tree's order, put at a
    /// place; between two workspaces there is none, and nothing changes.
    Slide(prop::sample::Index, Place),
    /// What a person does with a divider of the last picture.
    Pull(prop::sample::Index, Pull),
    Hold(Pg),
    Release,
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
        2 => page().prop_map(Step::Open),
        2 => page().prop_map(Step::Follow),
        1 => page().prop_map(Step::Below),
        2 => Just(Step::Close),
        2 => any::<prop::sample::Index>().prop_map(Step::Focus),
        2 => dir().prop_map(Step::Move),
        2 => (any::<prop::sample::Index>(), any::<prop::sample::Index>(), dir()).prop_map(|(i, j, d)| Step::Put(i, j, d)),
        1 => (any::<prop::sample::Index>(), place()).prop_map(|(i, p)| Step::Slide(i, p)),
        3 => (any::<prop::sample::Index>(), pull()).prop_map(|(i, p)| Step::Pull(i, p)),
        1 => page().prop_map(Step::Hold),
        1 => Just(Step::Release),
    ].boxed()
}

pub fn ids(tiles: &Tiles<Pg>) -> Vec<tiles::Id> {
    tiles
        .root()
        .iter()
        .flat_map(Tree::leaves)
        .map(Leaf::id)
        .collect()
}

/// What a run applies: an act, or a page followed, which `follow` opens with its chain.
#[derive(Debug, Clone)]
pub enum Made {
    Act(Act<Pg>),
    Follow(Pg),
}

/// What `step` is on `tiles` seen at `at`; none where it pulls a divider that is not there, or
/// leaves it where it is.
pub fn made(tiles: &Tiles<Pg>, at: Viewport, step: &Step) -> Option<Made> {
    Some(match step {
        Step::Follow(p) => Made::Follow(p.clone()),
        Step::Pull(i, pull) => {
            let dividers = arrange(tiles, at, &MEASURES).dividers;
            let divider = dividers.get(i.index(dividers.len().max(1)))?;
            Made::Act(divider.pulled(*pull)?)
        }
        _ => Made::Act(the_act(tiles, step)),
    })
}

/// The line at an index among the leaves but `docked`, put at `to`.
pub fn slide(tiles: &Tiles<Pg>, i: prop::sample::Index, to: Place, docked: Option<Id>) -> Act<Pg> {
    let mut ids = ids(tiles);
    ids.retain(|id| Some(*id) != docked);
    let k = i.index(ids.len());
    Act::Slide {
        before: ids[k],
        after: ids[(k + 1) % ids.len()],
        to,
        others: Vec::new(),
    }
}

fn the_act(tiles: &Tiles<Pg>, step: &Step) -> Act<Pg> {
    match step {
        Step::Open(p) | Step::Follow(p) => Act::Open(p.clone()),
        Step::Below(p) => Act::Below(p.clone()),
        Step::Close => Act::Close,
        Step::Focus(i) => {
            let ids = ids(tiles);
            Act::Focus(ids[i.index(ids.len())])
        }
        Step::Move(d) => Act::Move(*d),
        Step::Put(i, j, edge) => {
            let ids = ids(tiles);
            Act::Put {
                leaf: ids[i.index(ids.len())],
                beside: ids[j.index(ids.len())],
                edge: *edge,
            }
        }
        Step::Slide(i, to) => slide(tiles, *i, *to, None),
        Step::Pull(..) => unreachable!("a pull is read from a picture"),
        Step::Hold(p) => Act::Hold(p.clone()),
        Step::Release => Act::Release,
    }
}

pub fn apply(t: Tiles<Pg>, m: Made) -> Tiles<Pg> {
    match m {
        Made::Act(a) => act(t, a),
        Made::Follow(p) => follow(t, p),
    }
}

/// A run: a home, the measures, then acts, each with the viewport the person saw after it.
pub type Run = (Home, Measures, Viewport, Vec<(Step, Viewport)>);

pub fn run() -> impl Strategy<Value = Run> {
    (
        home(),
        measures(),
        viewport(),
        prop::collection::vec((step(), viewport()), 0..14),
    )
}

/// A state before an act, the act, the state after it, and the viewport it was seen on.
pub type State = (Tiles<Pg>, Option<Made>, Tiles<Pg>, Viewport);

/// Every state of the run with the viewport it was seen on, and the act that led to it.
pub fn states((home, policy): Home, first: Viewport, steps: &[(Step, Viewport)]) -> Vec<State> {
    let start = Tiles::new(home, policy).expect("the generated home is well formed");
    let mut out = vec![(start.clone(), None, start.clone(), first)];
    let mut now = start;
    let mut seen = first;
    for (s, at) in steps {
        let a = made(&now, seen, s);
        let next = match &a {
            Some(a) => apply(now.clone(), a.clone()),
            None => now.clone(),
        };
        out.push((now, a, next.clone(), *at));
        (now, seen) = (next, *at);
    }
    out
}
