//! What a well-formed desk is. `Desk::new` and `parse` answer only such desks, and every act keeps
//! one so.

use std::fmt;

use super::home::application;
use super::page::Home;
use super::path::Path;
use super::tree::Tree;

/// Why a desk is not well formed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unfit {
    /// The lines of a row or a path are out of order, or outside the room it has.
    Lines,
    /// More panes stand on the desk, or more pages in a path, than the policy lets.
    Crowded,
    /// A path holds one page twice.
    Again,
    /// Two paths belong to one application.
    Twice,
}

/// `page` reads a leaf's page; `most` bounds the panes, and the pages of each path.
pub(crate) fn check<L, P: Home>(
    panes: &Tree<L>,
    left: &[Path<L>],
    page: &impl Fn(&L) -> &P,
    most: usize,
) -> Result<(), Unfit> {
    let whole = |path: &Path<L>| Tree::Path(path.map(&|_| ())).ordered();
    if !panes.ordered() || !left.iter().all(whole) {
        return Err(Unfit::Lines);
    }
    let on = panes.paths();
    if on.len() > most {
        return Err(Unfit::Crowded);
    }
    let mut applications: Vec<P> = Vec::new();
    for path in on.into_iter().chain(left) {
        let held: Vec<&P> = path.pages().into_iter().map(page).collect();
        if held.len() > most {
            return Err(Unfit::Crowded);
        }
        if (1..held.len()).any(|k| held[..k].contains(&held[k])) {
            return Err(Unfit::Again);
        }
        let app = application(page(path.first()));
        if applications.contains(&app) {
            return Err(Unfit::Twice);
        }
        applications.push(app);
    }
    Ok(())
}

impl fmt::Display for Unfit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Unfit::Lines => "a row's lines are out of order or outside its room",
            Unfit::Crowded => "there are more panes, or more pages in a path, than there may be",
            Unfit::Again => "a path holds one page twice",
            Unfit::Twice => "two paths belong to one application",
        })
    }
}

impl std::error::Error for Unfit {}
