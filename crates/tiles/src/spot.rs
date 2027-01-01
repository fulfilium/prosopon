//! Where a new window would stand, which an act takes from what was seen.

use super::act::{Room, Spot};
use super::desktop::{Desktop, Rank, Window};
use super::layout::lay;
use super::measures::Measures;
use super::page::Home;
use super::picture::whole;
use super::px::Size;
use super::tree::Line;

/// The most windows that wait out of sight before another that opens lets one go.
const WAITING: usize = 7;

/// Where a window opened from the page `from` would stand: half of that page's window, if both
/// halves are then drawn. Else, where other windows are drawn, over the one of them left longest
/// ago; else over the window of `from`, where it stands beside it in a larger rectangle.
#[must_use]
pub fn spot<P: Home>(desktop: &Desktop<P>, from: &P, size: Size, m: &Measures) -> Spot<P> {
    let drawn = |desktop: &Desktop<P>| lay(&desktop.tree, whole(size), m).drawn();
    // The page of the new window is not known here, and no line between windows reads it.
    let opened = |half: Rank, line: Line| {
        let new = Window {
            at: from.clone(),
            above: 0,
        };
        drawn(&desktop.clone().opened(new, half, line))
    };
    let own = desktop.stands(from).map_or(0, |at| at.rank);
    let beside = opened(own, Line::Free);
    let others = drawn(desktop).into_iter().filter(|rank| *rank != own);
    let (half, line, drawn) = match others.max() {
        Some(longest) if !beside.contains(&(own + 1)) => {
            (longest, Line::End, opened(longest, Line::End))
        }
        Some(_) | None => (own, Line::Free, beside),
    };
    let pages: Vec<&P> = desktop.windows().collect();
    let waiting = (1..).zip(&pages).filter(|(rank, _)| !drawn.contains(rank));
    let waiting: Vec<&P> = waiting.map(|(_, page)| *page).collect();
    Spot {
        half: pages[usize::from(half)].clone(),
        line,
        room: match waiting.last() {
            Some(page) if waiting.len() > WAITING => Room::LetsGo((*page).clone()),
            Some(_) | None => Room::Enough,
        },
    }
}
