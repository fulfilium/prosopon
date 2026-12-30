//! Between workspaces, each named by its declared home.

use super::Tiles;
use super::opening::lined;
use super::page::Page;

/// To the workspace whose declared home is `page`: another one as it was left, the focused one back
/// to its home, whose lines stand where the workspace has them (`parse`). No other workspace
/// changes. `None` where `page` is no workspace's home.
#[must_use]
pub fn switch<P: Page>(tiles: &Tiles<P>, page: &P) -> Option<Tiles<P>> {
    let to = tiles.homes().position(|home| home == page)?;
    if to != tiles.root.index() {
        let root = tiles.root.clone().select(to);
        return Some(Tiles {
            root,
            ..tiles.clone()
        });
    }
    let fresh = tiles.grow(&tiles.home);
    let home = fresh.root.select(to).focus;
    let root = tiles.root.clone().on_focus(|_| home);
    let home = Tiles {
        root,
        next: fresh.next,
        ..tiles.clone()
    };
    Some(lined(home, tiles))
}
