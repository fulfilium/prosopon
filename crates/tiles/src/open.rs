//! What opens and what leaves: an application on a pane, and a page in a path.

use super::Desk;
use super::home::{application, homes};
use super::leaf::{Id, Leaf};
use super::opening::opening;
use super::page::{Home, Page};
use super::panes::{Axis, End, Pane};
use super::path::Path;
use super::tree::Spot;

/// The desk with the application of `page` in focus. A pane that shows it takes the focus. Else the
/// focused pane shows it where you were in it, or its first page, and what that pane showed is kept
/// for its own next time. No line between panes moves, and no other pane changes.
#[must_use]
pub fn open<P: Home>(desk: Desk<P>, page: &P) -> Desk<P> {
    if let Some(steps) = desk.shows(page) {
        return desk.focus(&steps);
    }
    let (mut desk, path) = desk.recalled(page);
    desk.left.push(desk.panes.path().clone());
    let here = desk.panes.here();
    let panes = desk.panes.clone().on_path(&here, |_, _| path);
    desk.with(panes)
}

/// The application of `page` in a new pane after the focused one, and in focus: `Act::Beside`.
pub(crate) fn beside<P: Home>(desk: Desk<P>, page: &P) -> Desk<P> {
    match desk.shows(page) {
        Some(steps) => desk.focus(&steps),
        None if desk.panes.paths().len() == desk.policy.bound() => desk,
        None => {
            let (desk, path) = desk.recalled(page);
            let here = desk.panes.here();
            let spot = Spot {
                steps: &here,
                axis: Axis::Across,
                side: End::After,
            };
            let panes = desk.panes.clone();
            let (panes, at) = panes.insert(&spot, path, &|line| opening(&desk.habits, &line));
            desk.with(panes.focus(&at))
        }
    }
}

/// The desk without the pane that holds the page `id`: `Act::Leave`.
pub(crate) fn leave<P: Home>(mut desk: Desk<P>, id: Id) -> Desk<P> {
    let Some((steps, _)) = desk.panes.find(&|l| l.id() == id) else {
        return desk;
    };
    let (panes, gone) = desk.panes.clone().remove(&steps);
    match gone {
        Some(Pane::Path(path)) => desk.left.push(path),
        // The only pane stays, and `find` names no pane that is a row.
        Some(Pane::Cross(_)) | None => {}
    }
    desk.with(panes)
}

/// The desk with `page` in the path in focus: `Act::Link`.
pub(crate) fn link<P: Home>(desk: Desk<P>, page: P) -> Desk<P> {
    let chain = homes(&page);
    let from = desk.focused().page();
    let between = match chain.iter().position(|c| c == from) {
        Some(k) if at(desk.panes.path(), &page).is_none() => chain[..k].to_vec(),
        Some(_) | None => Vec::new(),
    };
    between.into_iter().rev().chain([page]).fold(desk, one)
}

fn at<P: Page>(path: &Path<Leaf<P>>, page: &P) -> Option<usize> {
    path.pages().iter().position(|l| l.page() == page)
}

/// A page the path shows takes the focus; one of the kind and the application of the page in focus
/// takes its place; any other goes after it.
fn one<P: Home>(mut desk: Desk<P>, page: P) -> Desk<P> {
    let here = desk.panes.here();
    if let Some(k) = at(desk.panes.path(), &page) {
        let panes = desk.panes.on_path(&here, |_, path| path.focus(k));
        return Desk { panes, ..desk };
    }
    let from = desk.focused().page();
    let alike = from.kind() == page.kind() && application(from) == application(&page);
    let new = desk.mint(page);
    let grows = (desk.policy.beside(), desk.policy.bound());
    let panes = desk.panes.on_path(&here, |span, path| {
        if alike {
            path.replaced(new)
        } else {
            path.linked(new, grows, span, &|line| opening(&desk.habits, &line))
        }
    });
    Desk { panes, ..desk }
}
