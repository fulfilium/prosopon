//! Between workspaces, each named by its declared home.

use super::Tiles;
use super::page::Page;

/// To the workspace whose declared home is `page`: another one as it was left, the focused one back
/// to its home. No other workspace changes. `None` where `page` is no workspace's home.
#[must_use]
pub fn switch<P: Page>(tiles: &Tiles<P>, page: &P) -> Option<Tiles<P>> {
    let to = tiles.homes().position(|home| home == page)?;
    let mut out = tiles.clone();
    if to == tiles.root.index() {
        let fresh = tiles.grow(&tiles.home);
        out.next = fresh.next;
        out.root.focus.tree = fresh.root.select(to).focus.tree;
    } else {
        out.root = out.root.select(to);
    }
    Some(out)
}
