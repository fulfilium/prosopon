//! `Act::Put`: a pane taken from where it stands and put beside another.

use super::Desk;
use super::act::Dir;
use super::leaf::{Id, Leaf};
use super::opening::opening;
use super::page::Home;
use super::panes::Pane;
use super::tree::{Spot, Tree};

/// The pane that holds `leaf` next to the one that holds `beside`, on the side `edge` names. The
/// focused pane of each row stays, but a pane that goes passes its row's focus to its neighbour; the
/// moved pane has the focus where it had it.
pub(crate) fn put<P: Home>(desk: Desk<P>, leaf: Id, beside: Id, edge: Dir) -> Desk<P> {
    let was = &desk.panes;
    let at = |t: &Tree<Leaf<P>>, id: Id| t.find(&|l| l.id() == id).map(|(steps, _)| steps);
    let Some(from) = at(was, leaf) else {
        return desk;
    };
    let focused = was.focused().id();
    let (tree, taken) = was.clone().remove(&from);
    let (Some(Pane::Path(taken)), Some(to)) = (taken, at(&tree, beside)) else {
        return desk;
    };
    let (axis, side) = edge.along();
    let spot = Spot {
        steps: &to,
        axis,
        side,
    };
    let (tree, _) = tree.insert(&spot, taken, &|line| opening(&desk.habits, &line));
    let order = |t: &Tree<Leaf<P>>| -> Vec<Id> { t.leaves().iter().map(|l| l.id()).collect() };
    if tree.shape() == was.shape() && order(&tree) == order(was) {
        return desk;
    }
    let tree = match at(&tree, focused) {
        Some(steps) => tree.focus(&steps),
        None => tree,
    };
    desk.with(tree)
}
