//! How a move of the desk enters a history of desks.

use super::Desk;
use super::arrange::arrange;
use super::leaf::Leaf;
use super::measures::Measures;
use super::page::Home;
use super::px::Viewport;

/// A history takes a move as a new entry or reads its current entry again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entry {
    Push,
    Replace,
}

/// `Replace` where nothing new comes into view: `to` holds the pages of `from` in the same shapes,
/// and its focused leaf is one that `from` draws on `at`. A change of a line, of the place of a
/// page, or of the focus among tiles that are all drawn is such a move. `Push` where a page comes
/// or goes, and where the focus moves to a leaf that was not drawn, as a crumb's was.
#[must_use]
pub fn entry<P: Home>(from: &Desk<P>, to: &Desk<P>, at: Viewport, m: &Measures) -> Entry {
    let (before, after) = (from.panes.leaves(), to.panes.leaves());
    let drawn = arrange(from, at, m).tiles;
    let seen = counterpart(&before, &after, to.focused())
        .is_some_and(|l| drawn.iter().any(|t| t.id == l.id()));
    if seen && from.panes.shape() == to.panes.shape() && same_pages(&before, &after) {
        Entry::Replace
    } else {
        Entry::Push
    }
}

/// The leaf of `before` that `focused` of `after` stands for: the one of its id, else the one that
/// holds its page in the same order among the leaves of that page (a parsed tree has fresh ids).
fn counterpart<'a, P: Home>(
    before: &[&'a Leaf<P>],
    after: &[&Leaf<P>],
    focused: &Leaf<P>,
) -> Option<&'a Leaf<P>> {
    before
        .iter()
        .copied()
        .find(|l| l.id() == focused.id())
        .or_else(|| {
            let nth = after
                .iter()
                .take_while(|l| l.id() != focused.id())
                .filter(|l| l.page() == focused.page())
                .count();
            before
                .iter()
                .copied()
                .filter(|l| l.page() == focused.page())
                .nth(nth)
        })
}

fn same_pages<P: Home>(a: &[&Leaf<P>], b: &[&Leaf<P>]) -> bool {
    let mut rest: Vec<&P> = b.iter().map(|l| l.page()).collect();
    a.len() == rest.len()
        && a.iter().all(|l| {
            rest.iter()
                .position(|p| *p == l.page())
                .map(|i| rest.swap_remove(i))
                .is_some()
        })
}
