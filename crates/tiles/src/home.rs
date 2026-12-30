//! A page's chain: the pages it is opened from, up to the application it belongs to.

use super::page::Home;

/// The most steps a chain is followed: a host's `home` that never reaches a page answering itself
/// stops here, whatever the policy.
const GUARD: usize = 64;

/// The application `page` belongs to, named by its first page: the end of the page's `home` chain.
#[must_use]
pub fn application<P: Home>(page: &P) -> P {
    homes(page).pop().unwrap_or_else(|| page.clone())
}

/// The pages `page` is opened from, nearest first, up to its application: the first page that
/// answers itself, or repeats a page already on the chain, or the `GUARD`th.
pub(crate) fn homes<P: Home>(page: &P) -> Vec<P> {
    let mut chain: Vec<P> = Vec::new();
    let mut at = page.clone();
    while chain.len() < GUARD {
        let home = at.home();
        if home == at || home == *page || chain.contains(&home) {
            break;
        }
        chain.push(home.clone());
        at = home;
    }
    chain
}
