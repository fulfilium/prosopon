//! A layout kept as plain data: the tree of pages, without the address grammar and without
//! `Address`, which a host stores however it stores values and reads back.

use super::Tiles;
use super::form::{self, Unfit};
use super::leaf::Leaf;
use super::opening::Habit;
use super::page::Page;
use super::tabs::Tabs;
use super::tree::Tree;

/// What a device keeps: the tree as plain values of this crate's types, with each leaf's page,
/// each row's axis and focused pane and each line's place, and where the person last put a line
/// between two kinds of page. It holds no id, because an id names a page that is running, and a
/// stored layout runs nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Saved<P: Page> {
    pub root: Tabs<Tree<P>>,
    pub habits: Vec<Habit<P::Kind>>,
}

#[must_use]
pub fn save<P: Page>(tiles: &Tiles<P>) -> Saved<P> {
    let page = |leaf: &Leaf<P>| leaf.page().clone();
    Saved {
        root: tiles.root.clone().map(|_, tree| tree.map(&page)),
        habits: tiles.habits.clone(),
    }
}

/// The tiles of `lineage`'s home and policy that hold `saved`, each leaf with a fresh id after
/// those of `lineage`. A tree that is not well formed under the lineage's home and policy is
/// refused with the reason (`Unfit`) and never read as another tree; `parse` reads any string as
/// some tree.
///
/// # Errors
///
/// `Unfit` where `saved` is not a well-formed tree under the lineage's home and policy: the
/// same cases `Tiles::check` names.
pub fn load<P: Page>(saved: &Saved<P>, lineage: &Tiles<P>) -> Result<Tiles<P>, Unfit> {
    let most = lineage.policy.bound();
    form::check(&saved.root, &lineage.home, &Page::pin, most)?;
    Ok(Tiles {
        habits: saved.habits.clone(),
        ..lineage.grow(&saved.root)
    })
}
