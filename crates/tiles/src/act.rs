//! What a person does to the desk. No act reads a viewport, so a resize never changes the desk.

use super::Desk;
use super::leaf::{Id, Leaf};
use super::open::{beside, leave, link, open};
use super::opening::slid;
use super::page::{Home, Page};
use super::panes::{Axis, End};
use super::place::Place;
use super::put::put;
use super::tree::{At, Tree};

/// What a person or a host does to the desk, as data: `act` is the one function that applies it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Act<P> {
    /// A link, which never leaves the path in focus. A page the path holds takes the focus, and
    /// nothing else moves; it may stand in another pane too. Else a page of the kind and the
    /// application of the page in focus takes its place, and any other goes right after it
    /// (`Beside` says what becomes of the pages that stood there). Where the page in focus is on the
    /// page's `home` chain, the pages between the two open first, by the same rule.
    Link(P),
    /// The application the page belongs to: `open`.
    Open(P),
    /// The application the page belongs to in a new pane right after the focused one, where you were
    /// in it, and in focus. The focused pane gives it a part of its room. One that a pane shows takes
    /// the focus as in `Open`, and nothing changes on a desk with as many panes as the policy lets.
    Beside(P),
    /// Removes the page in focus from its path. The page before it takes its room and the focus, so
    /// the line before it goes and every other line stays; a close right after a link that added a
    /// page leaves the path as it was. The first page stays, for a path is always in its application.
    Close,
    /// Removes the pane that holds the page `Id`, and keeps its path for the next `Open` of its
    /// application. The pane before it takes its room, and its focus if it had it; for the first
    /// pane, the one after. The only pane stays.
    Leave(Id),
    /// Focuses the page `Id`, in its path and its pane: a crumb's or a tile's.
    Focus(Id),
    /// Swaps the focused pane with its neighbour, in the nearest row on the direction's axis that
    /// has one: the line between them stays, and the lines inside each go with it, scaled to its
    /// new room.
    Move(Dir),
    /// Takes the pane that holds the page `leaf` from where it stands and puts it next to the pane
    /// that holds `beside`, on `edge`: in that pane's row where it runs along the edge's axis, else
    /// in a new row of the two, which is how a row down is made. Its path is unchanged. Nothing
    /// changes for a pane that stands there already, for two pages of one pane, or for an id no page
    /// has. The page in focus stays in focus.
    Put { leaf: Id, beside: Id, edge: Dir },
    /// The person moved a line: the one between the page `before` and the page `after`, in one path
    /// or in two panes side by side. It stands at `to`, and a later line between the same two kinds
    /// of page opens there (`Habit`). `others` are the lines the viewport drew away from their
    /// places when the person took this one, each named the same way, with the place it was drawn
    /// at: they are written first, so the drawing the person moved the line in is the tree. No other
    /// line moves, except one that would be left on the wrong side of this one: it takes the same
    /// place. Nothing changes for leaves that no one line stands between. `Divider::pulled` makes
    /// this act.
    Slide {
        before: Id,
        after: Id,
        to: Place,
        others: Vec<(Id, Id, Place)>,
    },
}

/// Where `Act::Move` swaps the focused pane, and the edge `Act::Put` puts a pane on: before it
/// (`Left`, `Up`) or after it, along the axis each names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dir {
    Left,
    Right,
    Up,
    Down,
}

/// Total, and keeps the desk well formed (`Desk::check`).
pub fn act<P: Home>(desk: Desk<P>, act: Act<P>) -> Desk<P> {
    match act {
        Act::Link(page) => link(desk, page),
        Act::Open(page) => open(desk, &page),
        Act::Beside(page) => beside(desk, &page),
        Act::Close => {
            let here = desk.panes.here();
            let panes = desk.panes.on_path(&here, |_, path| path.closed());
            Desk { panes, ..desk }
        }
        Act::Leave(id) => leave(desk, id),
        Act::Focus(id) => match desk.panes.find(&|l| l.id() == id) {
            Some((steps, k)) => {
                let panes = desk.panes.on_path(&steps, |_, path| path.focus(k));
                Desk {
                    panes: panes.focus(&steps),
                    ..desk
                }
            }
            None => desk,
        },
        Act::Move(dir) => {
            let panes = shifted(desk.panes.clone(), dir);
            desk.with(panes)
        }
        Act::Put { leaf, beside, edge } => put(desk, leaf, beside, edge),
        Act::Slide {
            before,
            after,
            to,
            others,
        } => {
            let Some(at) = line(&desk.panes, before, after) else {
                return desk;
            };
            let panes =
                others
                    .iter()
                    .fold(desk.panes.clone(), |t, &(before, after, to)| {
                        match line(&t, before, after) {
                            Some(at) => t.slide(&at, to),
                            None => t,
                        }
                    });
            let panes = panes.slide(&at, to);
            let mut desk = desk.with(panes);
            slid(&mut desk.habits, &desk.panes, &at);
            desk
        }
    }
}

fn line<P>(tree: &Tree<Leaf<P>>, before: Id, after: Id) -> Option<At> {
    tree.between(&|l| l.id() == before, &|l| l.id() == after)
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
    let mut steps = tree.here();
    while let Some(k) = steps.last().copied() {
        let first = match side {
            End::Before => k.checked_sub(1),
            End::After => (k + 1 < tree.siblings(&steps).len()).then_some(k),
        };
        let two = first.filter(|_| tree.axis(&steps) == axis);
        steps.pop();
        if let Some(first) = two {
            return tree.swap(&steps, first);
        }
    }
    tree
}
