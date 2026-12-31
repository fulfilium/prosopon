//! How a move of the desktop enters a history of desktops.

use super::act::Act;
use super::desktop::Desktop;
use super::home::chain;
use super::measures::Measures;
use super::page::Home;
use super::picture::picture;
use super::px::Size;

/// What a history does with a move.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entry {
    /// A new entry.
    Push,
    /// The entry takes the new desktop.
    Replace,
    /// One step back in the history, to the entry before, which takes the new desktop.
    Back,
}

/// How `did`, which made `to` of `from`, enters the history. `before` is the desktop of the entry
/// before, where there is one.
///
/// A step is a press after which another window is in sight, or other pages in one: a window is
/// known by the page where it begins. Turning to another page and moving a line are no steps. A
/// window closed, or a way up, that leads to what the entry before shows goes back there: the same
/// windows, each with the same beginning and focus.
#[must_use]
pub fn entry<P: Home>(
    did: &Act<P>,
    before: Option<&Desktop<P>>,
    from: &Desktop<P>,
    to: &Desktop<P>,
    size: Size,
    m: &Measures,
) -> Entry {
    let up = match did {
        Act::Turn { .. } | Act::Slide(_) => return Entry::Replace,
        Act::Close(_) | Act::Gone(_) => true,
        Act::Go { from, to, .. } => from != to && chain(from).contains(to),
        Act::Open { .. } | Act::TakeOut { .. } | Act::Swap(..) | Act::Put { .. } => false,
    };
    if from == to {
        Entry::Replace
    } else if up && before.is_some_and(|before| same(before, to)) {
        Entry::Back
    } else if same_set(&sight(from, size, m), &sight(to, size, m)) {
        Entry::Replace
    } else {
        Entry::Push
    }
}

fn same<P: Home>(a: &Desktop<P>, b: &Desktop<P>) -> bool {
    a.here == b.here && same_set(&a.left, &b.left)
}

/// Each window in sight: where it begins, and the pages of it that are drawn.
fn sight<P: Home>(desktop: &Desktop<P>, size: Size, m: &Measures) -> Vec<(P, Vec<P>)> {
    let windows = picture(desktop, size, m).windows.into_iter();
    let each = windows.filter_map(|w| {
        let pages: Vec<P> = w.pages.into_iter().map(|p| p.page).collect();
        let begin = desktop.around(pages.first()?).into_iter().next()?;
        Some((begin, pages))
    });
    each.collect()
}

/// Neither holds one thing twice, since a page stands once.
fn same_set<T: PartialEq>(a: &[T], b: &[T]) -> bool {
    a.len() == b.len() && a.iter().all(|t| b.contains(t))
}
