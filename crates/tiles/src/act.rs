//! What a person does to the tree. No act reads a viewport, so a resize never changes the tree.

use super::Tiles;
use super::leaf::{Id, Leaf};
use super::open;
use super::opening::{opening, slid, undocked};
use super::page::{Page, Pin};
use super::panes::{Axis, End};
use super::place::Place;
use super::put::put;
use super::tree::{Spot, Tree};

/// What a person or a host does to the tree, as data: `act` is the one function that applies it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Act<P> {
    /// A page the focused workspace already shows takes the focus, and nothing else moves. Else a
    /// page of the focused leaf's kind replaces it; a pinned page is held (`Hold`) and focused, or
    /// replaces a focused pinned end; any other page goes beside (`open::beside`). An open from a
    /// pinned leaf is the same open from the free leaf before it (`open::origin`). `follow` opens
    /// a page's `home` chain first, as its bare address reads.
    Open(P),
    /// The page goes right below the focused leaf: after it in its row where that row runs down,
    /// and else in a new row down that the two of them are. The one act that makes a row down. From
    /// a pinned leaf, it is made from the free leaf before it; one alone in its workspace has the
    /// page above it. A pinned page opens as `Open` opens it: one page; a chain is `follow`'s.
    Below(P),
    /// Removes the focused leaf. The pane before it takes its room and the focus, so the line
    /// before it goes; for the first pane, the one after and the line after. Every other line
    /// stays, so a close right after an open leaves the tree as it was. A row left with one pane is
    /// replaced by it. A workspace's last free leaf stays, and so does its last leaf.
    Close,
    /// Focuses the leaf `Id`: a crumb's, a tile's, or a workspace's.
    Focus(Id),
    /// Swaps the focused pane with its neighbour, in the nearest row on the direction's axis that
    /// has one: the line between them stays, and the lines inside each go with it, scaled to its
    /// new room. Nothing moves when either pane holds a pinned leaf.
    Move(Dir),
    /// Takes the leaf `leaf` from where it stands, as `Close` would, and puts it next to the leaf
    /// `beside`, on `edge`: in `beside`'s row where that runs along the edge's axis, else in a new
    /// row of the two. The leaf keeps its id and its page and stays in its workspace, so the
    /// policy's `most` is never reached. Nothing changes for a leaf that stands there already, a
    /// leaf of another workspace, a pinned leaf, `beside` the leaf itself, or an id no tile holds.
    /// Beside a pinned leaf, a leaf goes before it. The focused leaf stays focused.
    Put { leaf: Id, beside: Id, edge: Dir },
    /// The person moved a line: the one between the pane that holds the leaf `before` and the pane
    /// right after it, which holds `after`. It stands at `to`,
    /// and a later line between the same two kinds of page opens there (`Habit`). `others` are the
    /// lines the viewport drew away from their places when the person took this one, each named the
    /// same way, with the place it was drawn at: they are written first, so the drawing the person
    /// moved the line in is the tree. No other line moves, except one that would be left on the
    /// wrong side of this one: it takes the same place. Nothing changes for leaves that no one line
    /// stands between. `Divider::pulled` makes this act.
    Slide {
        before: Id,
        after: Id,
        to: Place,
        others: Vec<(Id, Id, Place)>,
    },
    /// A pinned page docked at the focused workspace's end, the focus where it stands: it
    /// replaces a pinned end of another page, whose line stays, or stands after the workspace's
    /// panes where the workspace is a row across, and otherwise beside the whole workspace in a new
    /// row across. Every other workspace lets its pinned end go, but one that is that
    /// workspace's focused leaf, so one page is docked at a time. A pinned end that has the focus
    /// is the person's and stays, and a free page is not held. `Release` after it is `Release`.
    Hold(P),
    /// Every workspace's pinned end let go, the focus where it stands; one that is its
    /// workspace's focused leaf stays. Where its line stood is kept (`Habit`), so a page of that
    /// kind held again comes back there.
    Release,
}

/// Where `Act::Move` swaps the focused pane, and the edge `Act::Put` puts a leaf on: before it
/// (`Left`, `Up`) or after it, along the axis each names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dir {
    Left,
    Right,
    Up,
    Down,
}

/// Total, and keeps the tree well formed (`Tiles::check`). An open or a `Below` that would put
/// more free tiles in the workspace than the policy's `most` opens here instead.
pub fn act<P: Page>(tiles: Tiles<P>, act: Act<P>) -> Tiles<P> {
    match act {
        Act::Open(page) => opened(tiles, page),
        Act::Below(page) if page.pin() == Pin::Pinned => opened(tiles, page),
        Act::Below(page) => {
            let mut tiles = origin(tiles);
            let new = tiles.mint(page);
            let most = tiles.policy.bound();
            tiles.on_workspace(|tree, habits| {
                open::bounded(tree, new, most, |tree, new| {
                    let spot = Spot {
                        path: &tree.here(),
                        axis: Axis::Down,
                        side: open::side(&tree),
                    };
                    let (tree, at) = tree.insert(&spot, new, &|line| opening(habits, &line));
                    tree.focus(&at)
                })
            })
        }
        Act::Close => match (tiles.focused().page().pin(), open::free(&tiles.root.focus)) {
            (Pin::Free, n) if n <= 1 => tiles,
            (Pin::Free | Pin::Pinned, _) => tiles.on_workspace(|tree, _| {
                let here = tree.here();
                tree.remove(&here).0
            }),
        },
        Act::Focus(id) => focused(tiles, id),
        Act::Move(dir) => tiles.on_workspace(|tree, _| shifted(tree, dir)),
        Act::Put { leaf, beside, edge } => put(tiles, leaf, beside, edge),
        Act::Slide {
            before,
            after,
            to,
            others,
        } => {
            let Tiles {
                root, mut habits, ..
            } = tiles;
            let root = root.map(|_, tree| {
                let Some((row, k)) = between(&tree, before, after) else {
                    return tree;
                };
                let tree = others.iter().fold(tree, |t, &(before, after, to)| {
                    match between(&t, before, after) {
                        Some((row, k)) => t.slide(&row, k, to),
                        None => t,
                    }
                });
                let tree = tree.slide(&row, k, to);
                slid(&mut habits, &tree, &row, k);
                tree
            });
            Tiles {
                root,
                habits,
                ..tiles
            }
        }
        Act::Hold(page) => held(tiles, page),
        Act::Release => released(tiles),
    }
}

/// The tiles focused on the leaf `id`, in its workspace; as they are where none has it.
pub(crate) fn focused<P: Page>(tiles: Tiles<P>, id: Id) -> Tiles<P> {
    let found = tiles
        .root
        .iter()
        .enumerate()
        .find_map(|(i, w)| Some((i, w.path(&|l| l.id() == id)?)));
    match found {
        Some((i, path)) => Tiles {
            root: tiles.root.select(i).on_focus(|w| w.focus(&path)),
            ..tiles
        },
        None => tiles,
    }
}

/// The row and the pane in it that the line between the leaves `before` and `after` is after.
fn between<P>(tree: &Tree<Leaf<P>>, before: Id, after: Id) -> Option<(Vec<usize>, usize)> {
    let mut row = tree.path(&|l| l.id() == before)?;
    let other = tree.path(&|l| l.id() == after)?;
    let shared = row.iter().zip(&other).take_while(|(a, b)| a == b).count();
    let (&k, &next) = (row.get(shared)?, other.get(shared)?);
    row.truncate(shared);
    (next == k + 1).then_some((row, k))
}

pub(crate) fn opened<P: Page>(tiles: Tiles<P>, page: P) -> Tiles<P> {
    match shown(&tiles, &page) {
        Some(id) => focused(tiles, id),
        None => one(origin(tiles), page),
    }
}

/// The tiles focused where an open from the focused leaf is made (`open::origin`).
pub(crate) fn origin<P: Page>(tiles: Tiles<P>) -> Tiles<P> {
    tiles.on_workspace(|tree, _| open::origin(tree))
}

pub(crate) fn shown<P: Page>(tiles: &Tiles<P>, page: &P) -> Option<Id> {
    let leaves = tiles.root.focus.leaves();
    leaves.iter().find(|l| l.page() == page).map(|l| l.id())
}

pub(crate) fn one<P: Page>(tiles: Tiles<P>, page: P) -> Tiles<P> {
    if let Some(id) = shown(&tiles, &page) {
        return focused(tiles, id);
    }
    if tiles.focused().page().kind() == page.kind() {
        return here(tiles, page);
    }
    match page.pin() {
        Pin::Pinned => at_end(tiles, page),
        Pin::Free => {
            let mut tiles = tiles;
            let new = tiles.mint(page);
            let (most, beside) = (tiles.policy.bound(), tiles.policy.beside());
            tiles.on_workspace(|tree, habits| {
                open::bounded(tree, new, most, |tree, new| {
                    open::beside(tree, new, beside, &|line| opening(habits, &line))
                })
            })
        }
    }
}

fn here<P: Page>(mut tiles: Tiles<P>, page: P) -> Tiles<P> {
    let new = tiles.mint(page);
    tiles.on_workspace(|tree, _| {
        let here = tree.here();
        tree.replace(&here, new)
    })
}

/// A pinned page held and focused, or in place of a focused pinned end.
fn at_end<P: Page>(tiles: Tiles<P>, page: P) -> Tiles<P> {
    let tiles = docked_here(tiles, page.clone());
    let end = tiles.root.focus.end();
    match (*end.page() == page).then(|| end.id()) {
        Some(id) => focused(tiles, id),
        None => here(tiles, page),
    }
}

fn held<P: Page>(tiles: Tiles<P>, page: P) -> Tiles<P> {
    match page.pin() {
        Pin::Free => tiles,
        Pin::Pinned => let_go(docked_here(tiles, page), Where::Elsewhere),
    }
}

/// The pinned page at the focused workspace's end, where `Hold` docks it: a pinned end there stays
/// the same leaf if it has the same page, and is replaced if it has another, and its line stays. A
/// pinned end that stands elsewhere goes there. One that has the focus stays as it stands.
fn docked_here<P: Page>(mut tiles: Tiles<P>, page: P) -> Tiles<P> {
    let tree = &tiles.root.focus;
    let end = tree.end();
    let path = tree.path(&|l| l.id() == end.id()).unwrap_or_default();
    let there = path.len() == 1 && tree.runs(&path) == Axis::Across;
    let same = *end.page() == page;
    let pinned = match (page.pin(), end.page().pin()) {
        (Pin::Free, _) => return tiles,
        (Pin::Pinned, Pin::Free) => None,
        (Pin::Pinned, Pin::Pinned) if end.id() == tree.focused().id() || (there && same) => {
            return tiles;
        }
        (Pin::Pinned, Pin::Pinned) => Some(end.clone()),
    };
    let leaf = match pinned.clone() {
        Some(end) if same => end,
        Some(_) | None => tiles.mint(page),
    };
    tiles.on_workspace(|tree, habits| {
        if pinned.is_some() && there {
            return tree.replace(&path, leaf);
        }
        let tree = match pinned {
            Some(_) => tree.remove(&path).0,
            None => tree,
        };
        let last = match &tree {
            Tree::Row(Axis::Across, row) => vec![row.len() - 1],
            Tree::Row(Axis::Down, _) | Tree::Leaf(_) => Vec::new(),
        };
        let spot = Spot {
            path: &last,
            axis: Axis::Across,
            side: End::After,
        };
        tree.insert(&spot, leaf, &|line| opening(habits, &line)).0
    })
}

fn released<P: Page>(tiles: Tiles<P>) -> Tiles<P> {
    let_go(tiles, Where::Everywhere)
}

/// Which workspaces let their pinned ends go: every one, or every one but the focused.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Where {
    Everywhere,
    Elsewhere,
}

/// The workspaces `at` names without their pinned ends, but one that is its workspace's focused
/// leaf: the person's, in every workspace.
fn let_go<P: Page>(tiles: Tiles<P>, at: Where) -> Tiles<P> {
    let here = tiles.root.index();
    let Tiles {
        root, mut habits, ..
    } = tiles;
    let root = root.map(|i, tree| {
        let named = at == Where::Everywhere || i != here;
        match (
            tree.end().page().pin(),
            tree.end().id() == tree.focused().id(),
        ) {
            (Pin::Pinned, false) if named => undocked(&mut habits, tree),
            (Pin::Free | Pin::Pinned, _) => tree,
        }
    });
    Tiles {
        root,
        habits,
        ..tiles
    }
}

impl Dir {
    pub(crate) fn along(self) -> (Axis, End) {
        match self {
            Dir::Left => (Axis::Across, End::Before),
            Dir::Right => (Axis::Across, End::After),
            Dir::Up => (Axis::Down, End::Before),
            Dir::Down => (Axis::Down, End::After),
        }
    }
}

/// The tree with the focused pane and its neighbour in each other's places, in the nearest row that
/// has one that way.
fn shifted<P: Page>(tree: Tree<Leaf<P>>, dir: Dir) -> Tree<Leaf<P>> {
    let (axis, side) = dir.along();
    let mut path = tree.here();
    while let Some(k) = path.last().copied() {
        let row = tree.siblings(&path);
        let first = match side {
            End::Before => k.checked_sub(1),
            End::After => (k + 1 < row.len()).then_some(k),
        };
        let two = first.filter(|_| tree.runs(&path) == axis);
        path.pop();
        if let Some(first) = two {
            let pinned = row.iter().skip(first).take(2).any(|p| open::pinned(p));
            return if pinned {
                tree
            } else {
                tree.swap(&path, first)
            };
        }
    }
    tree
}
