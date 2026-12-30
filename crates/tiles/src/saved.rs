//! A desk kept as plain data: its paths of pages, without the address grammar and without `Address`,
//! which a host stores however it stores values and reads back.

use serde::{Deserialize, Serialize};

use super::Desk;
use super::form::{self, Unfit};
use super::leaf::Leaf;
use super::opening::Habit;
use super::page::{Home, Page};
use super::path::Path;
use super::tree::Tree;

/// What a device keeps: the panes, and where you were in each application that no pane shows, as
/// plain values of this crate's types with each line's place, and where the person last put a line
/// between two kinds of page. It holds no id, because an id names a page that is running, and a
/// stored desk runs nothing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    deny_unknown_fields,
    bound(
        serialize = "P: Serialize, P::Kind: Serialize",
        deserialize = "P: Deserialize<'de>, P::Kind: Deserialize<'de>"
    )
)]
pub struct Saved<P: Page> {
    pub panes: Tree<P>,
    pub left: Vec<Path<P>>,
    pub habits: Vec<Habit<P::Kind>>,
}

#[must_use]
pub fn save<P: Page>(desk: &Desk<P>) -> Saved<P> {
    let page = |leaf: &Leaf<P>| leaf.page().clone();
    Saved {
        panes: desk.panes.map(&page),
        left: desk.left.iter().map(|path| path.map(&page)).collect(),
        habits: desk.habits.clone(),
    }
}

/// The desk of `lineage`'s policy that holds `saved`, each leaf with a fresh id after those of
/// `lineage`. One that is not well formed is refused with the reason and never read as another;
/// `parse` reads any string as some desk.
///
/// # Errors
///
/// `Unfit` where `saved` is not well formed under the lineage's policy: the cases `Desk::check`
/// names.
pub fn load<P: Home>(saved: &Saved<P>, lineage: &Desk<P>) -> Result<Desk<P>, Unfit> {
    form::check(
        &saved.panes,
        &saved.left,
        &|page| page,
        lineage.policy.bound(),
    )?;
    let mut desk = lineage.grow(&saved.panes, &|_, _| None);
    desk.left = saved.left.iter().map(|path| desk.minted(path)).collect();
    desk.habits.clone_from(&saved.habits);
    Ok(desk)
}
