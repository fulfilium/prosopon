//! Where an open puts a page that is not of the focused leaf's kind: the rule that `act` and the
//! arrangement's probe share.

use super::Tile;
use super::page::Pin;
use super::panes::{End, Pane};
use super::place::Place;
use super::policy::Beside;
use super::tree::{Fresh, Spot, Tree};

/// Opens a page right after the focused leaf, in the leaf's row, or in a new row across where the
/// leaf is the whole workspace. The page takes the focus; `rule` says what becomes of the free
/// panes after the leaf. A pinned leaf here stands alone in its workspace (`origin` moved off any
/// other): the page goes before it. `line` puts the new line, where there is one.
pub(crate) fn beside<L: Tile>(
    tree: Tree<L>,
    new: L,
    rule: Beside,
    line: &impl Fn(Fresh<'_, L>) -> Place,
) -> Tree<L> {
    let path = tree.here();
    let side = side(&tree);
    let next = path.last().map_or(1, |k| k + 1);
    let free = tree
        .siblings(&path)
        .into_iter()
        .skip(next)
        .filter(|p| !pinned(p))
        .count();
    let axis = tree.runs(&path);
    match (rule, free, path.split_last()) {
        (Beside::Replace, 1.., Some((_, row))) => {
            let at = |k: usize| -> Vec<usize> { row.iter().copied().chain([k]).collect() };
            // Each that closes gives its room to the one before it, so the first of them has it
            // all when the page takes its place.
            let tree = (1..free).fold(tree, |t, _| t.remove(&at(next + 1)).0);
            tree.replace(&at(next), new).focus(&at(next))
        }
        (Beside::Replace | Beside::Insert, _, _) => {
            let spot = Spot {
                path: &path,
                axis,
                side,
            };
            let (tree, at) = tree.insert(&spot, new, line);
            tree.focus(&at)
        }
    }
}

/// The side of the focused leaf that a page opened from it goes on: after it, but before a pinned
/// one, which stays the workspace's end.
pub(crate) fn side<L: Tile>(tree: &Tree<L>) -> End {
    match tree.focused().pin() {
        Pin::Free => End::After,
        Pin::Pinned => End::Before,
    }
}

/// The tree focused where an open from its focused leaf is made: a pinned leaf opens from the free
/// leaf before it, the one the pane before it is focused on, so a link in a docked page opens as it
/// would from the page beside it. A pinned leaf alone in its workspace opens from itself.
pub(crate) fn origin<L: Tile>(tree: Tree<L>) -> Tree<L> {
    let mut path = tree.here();
    match (tree.focused().pin(), path.last_mut()) {
        (Pin::Pinned, Some(k)) if *k > 0 => {
            *k -= 1;
            tree.focus(&path)
        }
        (Pin::Pinned | Pin::Free, _) => tree,
    }
}

/// `grow` with `new`, unless it puts more than `most` free leaves in the workspace: then `new`
/// replaces the focused leaf. The act and the arrangement's probe open by this one rule.
pub(crate) fn bounded<L: Tile + Clone>(
    tree: Tree<L>,
    new: L,
    most: usize,
    grow: impl FnOnce(Tree<L>, L) -> Tree<L>,
) -> Tree<L> {
    let was = free(&tree);
    let grown = grow(tree.clone(), new.clone());
    let now = free(&grown);
    if now <= was || now <= most {
        grown
    } else {
        let here = tree.here();
        tree.replace(&here, new)
    }
}

/// A pane that holds a pinned leaf.
pub(crate) fn pinned<L: Tile>(pane: &Pane<L>) -> bool {
    pane.leaves().iter().any(|l| l.pin() == Pin::Pinned)
}

/// The free leaves of a workspace: what the policy's `most` bounds.
pub(crate) fn free<L: Tile>(tree: &Tree<L>) -> usize {
    tree.leaves()
        .iter()
        .filter(|l| l.pin() == Pin::Free)
        .count()
}
