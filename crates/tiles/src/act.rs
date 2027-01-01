//! What a person does to the desktop. No act reads the rectangle, so a resize never changes the
//! desktop: what the person saw when they pressed is in the act (`Spot`, `Slide`).

use super::desktop::{Desktop, Habit, Last, MOST, Pointer, Rank, Window};
use super::home::{application, chain, list};
use super::page::Home;
use super::place::Place;
use super::px::{Axis, Side};
use super::tree::{Line, Split};

/// What a person or an application does to the desktop, as data. A page names the window where it
/// stands. `Open` and the `to` of `Go` may name one that is not open, `Gone` also closes what is below
/// one, and the line of two pages is that of their kinds, open or not; any other act on a page that is
/// not open does nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Act<P> {
    /// `to` was pressed in the page `from`, or is a name over it. Where it stands, it takes the
    /// focus. Where one of the two is on the other's chain, the window goes there. Any other is a
    /// mention, and gets a window that begins at it.
    Go {
        from: P,
        to: P,
        spot: Spot<P>,
    },
    /// From Home, or from outside. Where the page stands, it takes the focus; where the nearest list
    /// over it stands, that window goes there. Where only something below it stands, the way leads down
    /// to the page in focus of the window left last of those, and the first window met on it shows the
    /// lists from `page` on. Else it gets a window with all the lists over it.
    /// An application's first page opens there where you were in it.
    Open {
        page: P,
        spot: Spot<P>,
    },
    /// A window of its own for a page that is not the first of its window, where the focus goes one
    /// level up.
    TakeOut {
        page: P,
        spot: Spot<P>,
    },
    /// `to` in the place of `from`: a page of the same list, or the list itself, which then points
    /// at `to`. A page that stands already changes nothing.
    Turn {
        from: P,
        to: P,
    },
    /// The window where the page stands goes. The only window stays.
    Close(P),
    /// The page is no more: a window that began at it or below it goes, and any other shows its list.
    Gone(P),
    Slide(Slide<P>),
    /// The windows of the two pages change places.
    Swap(P, P),
    /// The window of `page` gets half of the place of the window of `beside`, on `side`.
    Put {
        page: P,
        beside: P,
        side: Side,
    },
}

/// Where a new window would stand: half of this page's window, with this line. `spot` makes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spot<P> {
    pub half: P,
    pub line: Line,
    pub room: Room<P>,
}

/// Whether as many windows wait as may, and which one then goes when another opens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Room<P> {
    Enough,
    LetsGo(P),
}

/// One line moved, and with it the lines that stand still for the eye: each has another part of what
/// it divides now. `Divider::pulled` makes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Slide<P> {
    pub line: Between<P>,
    pub to: To,
    pub still: Vec<(Between<P>, Place)>,
}

/// A line, named by a page on each side of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Between<P> {
    /// The line of the split that has the two pages' windows on its two sides.
    Windows { first: P, second: P },
    /// The line between two pages of one window, which is that of their two kinds.
    Pages { axis: Axis, first: P, second: P },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum To {
    Place(Place),
    /// To the edge, with this side pushed out of sight.
    Off(Side),
}

/// Total, and keeps the desktop well formed (`Desktop::check`).
#[must_use]
pub fn act<P: Home>(desktop: Desktop<P>, act: Act<P>) -> Desktop<P> {
    let changed = match act {
        Act::Go { from, to, spot } => go(desktop, &from, to, &spot),
        Act::Open { page, spot } => open(desktop, page, &spot),
        Act::TakeOut { page, spot } => take_out(desktop, page, &spot),
        Act::Turn { from, to } => turn(desktop, &from, to),
        Act::Close(page) => match desktop.stands(&page) {
            Some(at) => desktop.without(at.rank),
            None => desktop,
        },
        Act::Gone(page) => gone(desktop, &page),
        Act::Slide(Slide { line, to, still }) => {
            let still = still.into_iter();
            let carried = still.fold(desktop, |d, (line, place)| {
                stood(d, &line, Line::Put(place))
            });
            match to {
                To::Place(place) => stood(carried, &line, Line::Put(place)),
                To::Off(side) => pushed(stood(carried, &line, Line::End), &line, side),
            }
        }
        Act::Swap(one, two) => swap(desktop, &one, &two),
        Act::Put { page, beside, side } => put(desktop, &page, &beside, side),
    };
    changed.settled()
}

fn go<P: Home>(desktop: Desktop<P>, from: &P, to: P, spot: &Spot<P>) -> Desktop<P> {
    if desktop.stands(from).is_none() {
        desktop
    } else if desktop.stands(&to).is_some() {
        focus(desktop, &to)
    } else if chain(&to).contains(from) {
        down(desktop, to)
    } else if chain(from).contains(&to) {
        up(desktop, to, from)
    } else {
        pop(desktop, to, spot)
    }
}

fn open<P: Home>(desktop: Desktop<P>, page: P, spot: &Spot<P>) -> Desktop<P> {
    if desktop.stands(&page).is_some() {
        return focus(desktop, &page);
    }
    if chain(&page).iter().any(|p| desktop.stands(p).is_some()) {
        return down(desktop, page);
    }
    let below = desktop.windows().find(|at| chain(*at).contains(&page));
    if let Some(below) = below.cloned() {
        return up(desktop, page, &below);
    }
    let first = application(&page);
    let mut at = page;
    if at == first {
        while let Some(Pointer {
            to,
            last: Last::InChild,
        }) = desktop.points_at(&at)
        {
            at = to.clone();
        }
    }
    beside(desktop, Window::from(&first, at), spot)
}

/// The focus on `page`, where it stands.
fn focus<P: Home>(desktop: Desktop<P>, page: &P) -> Desktop<P> {
    let Some(at) = desktop.stands(page) else {
        return desktop;
    };
    let mut desktop = desktop.raised(at.rank, 0);
    desktop.here = Window::from(&at.pages[0], page.clone());
    desktop
}

/// `page` in the window of the nearest page over it that stands.
fn down<P: Home>(desktop: Desktop<P>, page: P) -> Desktop<P> {
    let over = chain(&page);
    let Some(at) = over.iter().rev().find_map(|p| desktop.stands(p)) else {
        return desktop;
    };
    let mut desktop = desktop.raised(at.rank, 0);
    desktop.here = Window::from(&at.pages[0], page);
    desktop
}

/// `page` over what stands below it on the way to `below`: the window met first shows the lists from
/// `page` to its own first page.
fn up<P: Home>(desktop: Desktop<P>, page: P, below: &P) -> Desktop<P> {
    let way = chain(below);
    let under = way.iter().skip_while(|p| **p != page).skip(1);
    let mut passed: Vec<P> = Vec::new();
    for next in under {
        passed.push(next.clone());
        let Some(at) = desktop.stands(next) else {
            continue;
        };
        let mut desktop = desktop.raised(at.rank, 0);
        for to in passed {
            desktop.points.put(Pointer {
                to,
                last: Last::InChild,
            });
        }
        desktop.here = Window { at: page, above: 0 };
        return desktop;
    }
    desktop
}

/// A window that begins at `page`.
fn pop<P: Home>(desktop: Desktop<P>, page: P, spot: &Spot<P>) -> Desktop<P> {
    beside(desktop, Window { at: page, above: 0 }, spot)
}

/// The window `new` where `spot` says, or at half of the window in focus where that names no window.
/// The window that `spot` lets go goes, or the one left longest ago where there is one too many.
fn beside<P: Home>(desktop: Desktop<P>, new: Window<P>, spot: &Spot<P>) -> Desktop<P> {
    let half = desktop.stands(&spot.half).map_or(0, |at| at.rank);
    let goes = match &spot.room {
        Room::Enough => None,
        Room::LetsGo(page) => desktop.stands(page).map(|at| at.rank),
    };
    let last = Rank::try_from(desktop.left.len()).ok();
    let last = last.filter(|last| usize::from(*last) + 1 >= MOST);
    let opened = desktop.opened(new, half, spot.line);
    match goes.or(last) {
        // Its list remembers first where the focus went, as where a person closes it.
        Some(rank) => opened.settled().without(rank + 1),
        None => opened,
    }
}

fn take_out<P: Home>(mut desktop: Desktop<P>, page: P, spot: &Spot<P>) -> Desktop<P> {
    let Some(at) = desktop.stands(&page) else {
        return desktop;
    };
    let Some(over) = at.index.checked_sub(1) else {
        return desktop;
    };
    let window = desktop.window_mut(at.rank);
    if usize::from(window.above) > over {
        *window = Window::from(&at.pages[0], at.pages[over].clone());
    }
    pop(desktop, page, spot)
}

fn turn<P: Home>(mut desktop: Desktop<P>, from: &P, to: P) -> Desktop<P> {
    let Some(over) = list(&to).filter(|_| desktop.stands(&to).is_none()) else {
        return desktop;
    };
    // Of the list itself, what turns is the page after it in its window.
    let (at, turned) = match desktop.stands(from) {
        Some(at) if *from == over => {
            let next = at.index + 1;
            (at, next)
        }
        Some(at) if list(from).as_ref() == Some(&over) => {
            let own = at.index;
            (at, own)
        }
        Some(_) | None => return desktop,
    };
    let old = desktop.points_at(&over).cloned();
    if *from == over || old.as_ref().is_some_and(|p| p.to == *from) {
        desktop.points.put(Pointer {
            to: to.clone(),
            last: old.map_or(Last::InList, |p| p.last),
        });
    }
    let window = desktop.window_mut(at.rank);
    if turned == 0 {
        *window = Window { at: to, above: 0 };
    } else if usize::from(window.above) >= turned {
        *window = Window::from(&at.pages[0], to);
    }
    desktop
}

fn gone<P: Home>(mut desktop: Desktop<P>, page: &P) -> Desktop<P> {
    // The windows left longest ago first, so the one that stays where all began below is the latest.
    let count = desktop.windows().count();
    for rank in (0..Rank::try_from(count).unwrap_or(Rank::MAX)).rev() {
        let pages = desktop.pages(rank);
        if chain(&pages[0]).contains(page) {
            if let Some(over) = list(page).filter(|_| desktop.left.is_empty()) {
                desktop.here = Window { at: over, above: 0 };
            }
            desktop = desktop.without(rank);
        } else if let Some(over) = pages.iter().position(|p| p == page) {
            let window = desktop.window_mut(rank);
            if usize::from(window.above) >= over {
                *window = Window::from(&pages[0], pages[over - 1].clone());
            }
        }
    }
    desktop.points.keep(|p| !chain(&p.to).contains(page));
    desktop
}

/// The line `line` in the state `to`.
fn stood<P: Home>(mut desktop: Desktop<P>, line: &Between<P>, to: Line) -> Desktop<P> {
    match line {
        Between::Windows { first, second } => {
            if let Some(split) = split(&mut desktop, first, second) {
                split.line = to;
            }
        }
        Between::Pages {
            axis,
            first,
            second,
        } => desktop.habits.put(Habit {
            axis: *axis,
            first: first.kind(),
            second: second.kind(),
            line: to,
        }),
    }
    desktop
}

fn split<'d, P: Home>(
    desktop: &'d mut Desktop<P>,
    first: &P,
    second: &P,
) -> Option<&'d mut Split<Rank>> {
    let (first, second) = (desktop.stands(first)?, desktop.stands(second)?);
    desktop.tree.between(first.rank, second.rank)
}

/// The side that stays in sight has the later window, or the page in focus, so that a line at its end
/// shows it. The last window of that side comes just before the later one of the side `off`, so no
/// other split shows another side, and the focus changes only where it was pushed away.
fn pushed<P: Home>(mut desktop: Desktop<P>, line: &Between<P>, off: Side) -> Desktop<P> {
    match line {
        Between::Windows { first, second } => {
            let Some(split) = split(&mut desktop, first, second) else {
                return desktop;
            };
            let (first, second) = (split.first.least(), split.second.least());
            match off {
                Side::First => desktop.raised(second, first),
                Side::Second => desktop.raised(first, second),
            }
        }
        Between::Pages { first, second, .. } => {
            let Some(at) = desktop.stands(first) else {
                return desktop;
            };
            let index = at.pages.iter().position(|p| p == second);
            let window = desktop.window_mut(at.rank);
            let focus = usize::from(window.above);
            let to = match (off, index) {
                (Side::First, Some(second)) if focus < second => second,
                (Side::Second, Some(second)) if focus >= second => at.index,
                (Side::First | Side::Second, _) => return desktop,
            };
            *window = Window::from(&at.pages[0], at.pages[to].clone());
            desktop
        }
    }
}

fn swap<P: Home>(mut desktop: Desktop<P>, one: &P, two: &P) -> Desktop<P> {
    if let (Some(one), Some(two)) = (desktop.stands(one), desktop.stands(two)) {
        let (one, two) = (one.rank, two.rank);
        desktop.tree = desktop.tree.map(&|r| match r {
            r if r == one => two,
            r if r == two => one,
            r => r,
        });
    }
    desktop
}

fn put<P: Home>(mut desktop: Desktop<P>, page: &P, beside: &P, side: Side) -> Desktop<P> {
    if let (Some(own), Some(other)) = (desktop.stands(page), desktop.stands(beside))
        && own.rank != other.rank
        && let Some(rest) = desktop.tree.clone().without(own.rank)
    {
        desktop.tree = rest.halved(other.rank, Line::Free, own.rank, side);
    }
    desktop
}
