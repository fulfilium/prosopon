//! What a well-formed tree is. `Tiles::new` and `parse` answer only such trees, and every act
//! keeps one so.

use std::fmt;

use super::page::Pin;
use super::tabs::Tabs;
use super::tree::Tree;

/// Why a tree is not well formed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unfit {
    /// The number of workspaces is not the home's.
    Root,
    /// Two workspaces of the home are declared with one page, which would name both.
    Twin,
    /// A row's lines are out of order, or outside the room the lines around the row leave it.
    Lines,
    /// A workspace holds more free leaves than the policy's `most`.
    Crowded,
    /// A workspace holds two pinned leaves, or one that is not its end: the last leaf, reached
    /// through the last pane of each row.
    Pin,
}

/// `pin` reads a leaf's pin; `home` has the workspaces the tree must have; `most` bounds a
/// workspace's free leaves.
pub(crate) fn check<L, H>(
    root: &Tabs<Tree<L>>,
    home: &Tabs<Tree<H>>,
    pin: &impl Fn(&L) -> Pin,
    most: usize,
) -> Result<(), Unfit> {
    if root.len() != home.len() {
        return Err(Unfit::Root);
    }
    root.iter().try_for_each(|w| workspace(w, pin, most))
}

/// No two workspaces are declared with one page.
pub(crate) fn named_apart<P: PartialEq>(home: &Tabs<Tree<P>>) -> Result<(), Unfit> {
    let names: Vec<&P> = home.iter().map(Tree::focused).collect();
    if (1..names.len()).any(|i| names[..i].contains(&names[i])) {
        return Err(Unfit::Twin);
    }
    Ok(())
}

fn workspace<L>(tree: &Tree<L>, pin: &impl Fn(&L) -> Pin, most: usize) -> Result<(), Unfit> {
    if !tree.ordered() {
        return Err(Unfit::Lines);
    }
    let leaves = tree.leaves();
    let pinned = leaves.iter().filter(|l| pin(l) == Pin::Pinned).count();
    if leaves.len() - pinned > most {
        return Err(Unfit::Crowded);
    }
    let end_pinned = pin(tree.end()) == Pin::Pinned;
    match (pinned, end_pinned) {
        (0, _) | (1, true) => Ok(()),
        _ => Err(Unfit::Pin),
    }
}

impl fmt::Display for Unfit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Unfit::Root => "the workspaces are not as many as the home's",
            Unfit::Twin => "two workspaces are declared with one page",
            Unfit::Lines => "a row's lines are out of order or outside its room",
            Unfit::Crowded => "a workspace holds more free tiles than it may",
            Unfit::Pin => "a workspace's pinned leaf is not its one end",
        })
    }
}

impl std::error::Error for Unfit {}
