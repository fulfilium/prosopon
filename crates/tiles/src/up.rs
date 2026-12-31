//! `‹`: one level up.

use super::act::{Act, Room, Spot};
use super::desktop::Desktop;
use super::home::list;
use super::page::Home;
use super::tree::Line;

/// What `‹` does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Up<P> {
    /// This act, after which the page `shows` has the focus: the list over the page in focus, or
    /// where that is not in the window, the page in focus of the window left last.
    Does { act: Act<P>, shows: P },
    /// The page in focus is an application's first: Home comes, where it is not in sight.
    Home,
}

#[must_use]
pub fn up<P: Home>(desktop: &Desktop<P>) -> Up<P> {
    let at = desktop.focused().clone();
    let Some(over) = list(&at) else {
        return Up::Home;
    };
    match desktop.left.first() {
        Some(back) if desktop.here.above == 0 => Up::Does {
            act: Act::Close(at),
            shows: back.at.clone(),
        },
        Some(_) | None => Up::Does {
            act: Act::Go {
                from: at.clone(),
                to: over.clone(),
                // The list is open or over this window, so no window opens.
                spot: Spot {
                    half: at,
                    line: Line::Free,
                    room: Room::Enough,
                },
            },
            shows: over,
        },
    }
}
