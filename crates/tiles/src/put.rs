//! `Act::Put`: a leaf taken from where it stands and put beside another leaf of its workspace.

use super::Tiles;
use super::act::Dir;
use super::leaf::{Id, Leaf};
use super::opening::opening;
use super::page::{Page, Pin};
use super::panes::{End, Pane};
use super::tree::{Spot, Tree};

/// The leaf `leaf` next to `beside`, on the side `edge` names (`Act::Put`). The focused leaf of
/// each row stays, but a leaf that goes passes its row's focus to its neighbour; the moved leaf has
/// the focus where it had it.
pub(crate) fn put<P: Page>(tiles: Tiles<P>, leaf: Id, beside: Id, edge: Dir) -> Tiles<P> {
    let Tiles { root, habits, .. } = tiles;
    let root = root.map(|_, was| {
        let at = |t: &Tree<Leaf<P>>, id: Id| t.path(&|l| l.id() == id);
        let (Some(from), Some(_)) = (at(&was, leaf), at(&was, beside)) else {
            return was;
        };
        let focused = was.focused().id();
        let (tree, taken) = was.clone().remove(&from);
        let (Some(Pane::Leaf(taken)), Some(to)) = (taken, at(&tree, beside)) else {
            return was;
        };
        if taken.page().pin() == Pin::Pinned {
            return was;
        }
        let last = tree.end();
        let (axis, side) = edge.along();
        let side = if last.id() == beside && last.page().pin() == Pin::Pinned {
            End::Before
        } else {
            side
        };
        let spot = Spot {
            path: &to,
            axis,
            side,
        };
        let (tree, _) = tree.insert(&spot, taken, &|line| opening(&habits, &line));
        let order = |t: &Tree<Leaf<P>>| -> Vec<Id> { t.leaves().iter().map(|l| l.id()).collect() };
        if tree.shape() == was.shape() && order(&tree) == order(&was) {
            return was;
        }
        match at(&tree, focused) {
            Some(path) => tree.focus(&path),
            None => tree,
        }
    });
    Tiles {
        root,
        habits,
        ..tiles
    }
}
