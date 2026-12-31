//! A page's chain: the pages it is opened from, up to the application it belongs to.

use super::page::Home;

/// The most steps a chain is followed: a host's `home` that never reaches a page answering itself
/// stops here.
const GUARD: usize = 64;

/// The application `page` belongs to, named by its first page: the end of the page's `home` chain.
#[must_use]
pub fn application<P: Home>(page: &P) -> P {
    chain(page).swap_remove(0)
}

/// The list `page` is opened from; `None` for an application's first page.
pub(crate) fn list<P: Home>(page: &P) -> Option<P> {
    Some(page.home()).filter(|home| home != page)
}

/// The way from the application's first page to `page`, both of them in it: it ends at the first
/// page that answers itself, or repeats a page already on the way, or at the `GUARD`th.
pub(crate) fn chain<P: Home>(page: &P) -> Vec<P> {
    let mut way = vec![page.clone()];
    let mut at = page.home();
    while way.len() < GUARD && !way.contains(&at) {
        way.push(at.clone());
        at = at.home();
    }
    way.reverse();
    way
}
