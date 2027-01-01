//! The desktop: its windows in the order in which they had the focus, where each stands, and what
//! each list points at.

use std::fmt;

use serde::{Deserialize, Serialize};

use super::act::Between;
use super::home::{chain, list};
use super::once::{About, Once};
use super::page::{Address, Home, Page};
use super::px::{Axis, Side};
use super::tree::{Line, Tree};

/// A window's place in the order of focus: 0 has the focus, and the last was left longest ago.
pub(crate) type Rank = u8;

/// The most windows a desktop has. It keeps the tree shallow enough for every reader of a stored
/// one, and a screen has no room for so many.
pub(crate) const MOST: usize = 32;

/// A stretch of a chain: the page in focus, and how many pages above it are open here. What is open
/// below the focus is what the lists point at.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    deny_unknown_fields,
    bound(serialize = "P: Address", deserialize = "P: Address")
)]
pub(crate) struct Window<P> {
    #[serde(with = "printed")]
    pub at: P,
    pub above: u8,
}

/// The child last open in a list, which is `to`'s own, and whether you were in the list or in the
/// child.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    deny_unknown_fields,
    bound(serialize = "P: Address", deserialize = "P: Address")
)]
pub(crate) struct Pointer<P> {
    #[serde(with = "printed")]
    pub to: P,
    pub last: Last,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Last {
    InList,
    InChild,
}

/// Where a person put the line between two kinds of page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Habit<K> {
    pub axis: Axis,
    pub first: K,
    pub second: K,
    pub line: Line,
}

impl<P: Home> About for Pointer<P> {
    fn same(&self, other: &Self) -> bool {
        self.to.home() == other.to.home()
    }
}

impl<K: Eq> About for Habit<K> {
    fn same(&self, other: &Self) -> bool {
        (self.axis, &self.first, &self.second) == (other.axis, &other.first, &other.second)
    }
}

/// `here` has the focus; `left` is the others, the one left last at the start. The tree's windows are
/// their places in that order, so two desktops that mean the same are equal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Desktop<P: Page> {
    pub(crate) here: Window<P>,
    pub(crate) left: Vec<Window<P>>,
    pub(crate) tree: Tree<Rank>,
    pub(crate) points: Once<Pointer<P>>,
    pub(crate) habits: Once<Habit<P::Kind>>,
}

/// A page is kept as its address prints it, so a page type needs no serde of its own.
mod printed {
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    use crate::page::Address;

    pub fn serialize<P: Address, S: Serializer>(page: &P, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_str(&page.print())
    }

    pub fn deserialize<'de, P: Address, D: Deserializer<'de>>(from: D) -> Result<P, D::Error> {
        let address = String::deserialize(from)?;
        P::parse(&address).ok_or_else(|| D::Error::custom(format!("{address:?} names no page")))
    }
}

/// A desktop as plain data, which nobody has checked: `load` does.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    deny_unknown_fields,
    bound(
        serialize = "P: Address, P::Kind: Serialize",
        deserialize = "P: Address, P::Kind: Deserialize<'de>"
    )
)]
pub struct Saved<P: Page> {
    here: Window<P>,
    left: Vec<Window<P>>,
    tree: Tree<Rank>,
    points: Once<Pointer<P>>,
    habits: Once<Habit<P::Kind>>,
}

/// Why a desktop is not well formed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unfit {
    /// It has more windows than a desktop may.
    Crowded,
    /// The tree does not hold each window of the order of focus once.
    Order,
    /// A window has more pages above its focus than there are.
    Above,
    /// A page stands twice.
    Twice,
    /// A list points at two pages, a page without a list is pointed at, or a list says another page
    /// than its window shows.
    Points,
    /// A line between two kinds of page has two places.
    Habits,
}

#[must_use]
pub fn save<P: Page>(desktop: &Desktop<P>) -> Saved<P> {
    let Desktop {
        here,
        left,
        tree,
        points,
        habits,
    } = desktop.clone();
    Saved {
        here,
        left,
        tree,
        points,
        habits,
    }
}

/// The desktop `saved` is, or why it is none.
pub fn load<P: Home>(saved: Saved<P>) -> Result<Desktop<P>, Unfit> {
    let Saved {
        here,
        left,
        tree,
        points,
        habits,
    } = saved;
    let desktop = Desktop {
        here,
        left,
        tree,
        points,
        habits,
    };
    desktop.check()?;
    Ok(desktop)
}

impl<P: Home> Window<P> {
    /// It begins at `begin`, or at the application where that is not over `at`.
    pub(crate) fn from(begin: &P, at: P) -> Window<P> {
        let way = chain(&at);
        let above = way.iter().rev().position(|p| p == begin);
        let above = u8::try_from(above.unwrap_or(way.len() - 1)).unwrap_or(u8::MAX);
        Window { at, above }
    }

    /// The pages from where it begins to its focus.
    fn core(&self) -> Vec<P> {
        let mut way = chain(&self.at);
        way.split_off(way.len().saturating_sub(1 + usize::from(self.above)))
    }
}

impl<P: Home> Desktop<P> {
    /// One window, with `page` and the lists around it.
    #[must_use]
    pub fn new(page: &P) -> Desktop<P> {
        Desktop {
            here: Window::from(&super::application(page), page.clone()),
            left: Vec::new(),
            tree: Tree::Window(0),
            points: Once::default(),
            habits: Once::default(),
        }
        .settled()
    }

    /// The page in focus.
    #[must_use]
    pub fn focused(&self) -> &P {
        &self.here.at
    }

    /// The page in focus of each window, in the order in which the windows had the focus.
    pub fn windows(&self) -> impl Iterator<Item = &P> {
        self.order().map(|w| &w.at)
    }

    /// The pages open in the window where `page` stands, from where it begins to the deepest; none
    /// where `page` is not open.
    #[must_use]
    pub fn around(&self, page: &P) -> Vec<P> {
        self.stands(page)
            .map_or(Vec::new(), |at| self.pages(at.rank))
    }

    /// Whether a person put this line between two pages of one window at its end, where it stays until it is pulled
    /// back. A side also waits where there is no room for both, and then no line is at its end.
    #[must_use]
    pub fn ended(&self, line: &Between<P>) -> bool {
        let Between::Pages {
            axis,
            first,
            second,
        } = line
        else {
            return false;
        };
        self.habit(*axis, first, second) == Line::End
    }

    /// The line a person has between two pages of these kinds along `axis`; `Free` where they put none.
    pub(crate) fn habit(&self, axis: Axis, first: &P, second: &P) -> Line {
        let habit = Habit {
            axis,
            first: first.kind(),
            second: second.kind(),
            line: Line::Free,
        };
        let mut habits = self.habits.iter();
        habits
            .find(|h| h.same(&habit))
            .map_or(Line::Free, |h| h.line)
    }

    /// Whether what the types leave open holds. `new`, `act`, `parse` and `load` answer no other
    /// desktop.
    pub fn check(&self) -> Result<(), Unfit> {
        let count = self.order().count();
        if count > MOST {
            return Err(Unfit::Crowded);
        }
        let mut ranks = self.tree.leaves();
        ranks.sort_unstable();
        if !ranks.into_iter().map(usize::from).eq(0..count) {
            return Err(Unfit::Order);
        }
        let mut standing: Vec<P> = Vec::new();
        for window in self.order() {
            if usize::from(window.above) >= chain(&window.at).len() {
                return Err(Unfit::Above);
            }
            let core = window.core();
            if core.iter().any(|p| standing.contains(p)) {
                return Err(Unfit::Twice);
            }
            standing.extend(core);
        }
        let children = self.points.iter().all(|p| list(&p.to).is_some());
        if !children || !self.points.once() || self.clone().settled().points != self.points {
            return Err(Unfit::Points);
        }
        if !self.habits.once() {
            return Err(Unfit::Habits);
        }
        Ok(())
    }

    pub(crate) fn order(&self) -> impl Iterator<Item = &Window<P>> {
        std::iter::once(&self.here).chain(&self.left)
    }

    /// The pages of the window `rank`, from where it begins to the deepest: its stretch, and below
    /// that what each list points at, up to a page that stands in another window.
    pub(crate) fn pages(&self, rank: Rank) -> Vec<P> {
        let mut elsewhere: Vec<P> = Vec::new();
        let mut pages: Vec<P> = Vec::new();
        for (k, window) in (0..).zip(self.order()) {
            if k == rank {
                pages = window.core();
            } else {
                elsewhere.extend(window.core());
            }
        }
        while let Some(to) = pages.last().and_then(|p| self.points_at(p)) {
            if elsewhere.contains(&to.to) {
                break;
            }
            pages.push(to.to.clone());
        }
        pages
    }

    pub(crate) fn points_at(&self, list: &P) -> Option<&Pointer<P>> {
        self.points.iter().find(|p| p.to.home() == *list)
    }

    /// The window where `page` stands, and its place in it.
    pub(crate) fn stands(&self, page: &P) -> Option<Stands<P>> {
        (0..).zip(self.order()).find_map(|(rank, _)| {
            let pages = self.pages(rank);
            let index = pages.iter().position(|p| p == page)?;
            Some(Stands { rank, pages, index })
        })
    }

    /// The desktop where each list of a window points at the page after it there, and remembers
    /// whether the focus is on it or further down.
    pub(crate) fn settled(mut self) -> Desktop<P> {
        let cores: Vec<Vec<P>> = self.order().map(Window::core).collect();
        for core in cores {
            for to in core.iter().skip(1) {
                self.points.put(Pointer {
                    to: to.clone(),
                    last: Last::InChild,
                });
            }
            let at = core.last().and_then(|at| self.points_at(at)).cloned();
            if let Some(at) = at {
                self.points.put(Pointer {
                    last: Last::InList,
                    ..at
                });
            }
        }
        self
    }

    /// The window `rank` moved to the earlier place `to` in the order of focus.
    pub(crate) fn raised(mut self, rank: Rank, to: Rank) -> Desktop<P> {
        if to >= rank {
            return self;
        }
        let window = self.left.remove(usize::from(rank) - 1);
        match usize::from(to).checked_sub(1) {
            None => {
                let here = std::mem::replace(&mut self.here, window);
                self.left.insert(0, here);
            }
            Some(k) => self.left.insert(k, window),
        }
        self.tree = self.tree.map(&|r| {
            if r == rank {
                to
            } else if (to..rank).contains(&r) {
                r + 1
            } else {
                r
            }
        });
        self
    }

    /// With the window `new`, which has the focus and half of the place of the window `half`.
    pub(crate) fn opened(mut self, new: Window<P>, half: Rank, line: Line) -> Desktop<P> {
        self.left.insert(0, std::mem::replace(&mut self.here, new));
        let tree = self.tree.map(&|r| r + 1);
        self.tree = tree.halved(half + 1, line, 0, Side::Second);
        self
    }

    /// Without the window `rank`, whose split goes with it. The only window stays.
    pub(crate) fn without(mut self, rank: Rank) -> Desktop<P> {
        let Some(tree) = self.tree.clone().without(rank) else {
            return self;
        };
        if rank == 0 {
            self.here = self.left.remove(0);
        } else {
            self.left.remove(usize::from(rank) - 1);
        }
        self.tree = tree.map(&|r| if r > rank { r - 1 } else { r });
        self
    }

    pub(crate) fn window(&self, rank: Rank) -> &Window<P> {
        match rank.checked_sub(1) {
            None => &self.here,
            Some(k) => &self.left[usize::from(k)],
        }
    }

    pub(crate) fn window_mut(&mut self, rank: Rank) -> &mut Window<P> {
        match rank.checked_sub(1) {
            None => &mut self.here,
            Some(k) => &mut self.left[usize::from(k)],
        }
    }
}

/// Where a page stands: in `pages`, those of the window `rank`, at `index`.
pub(crate) struct Stands<P> {
    pub rank: Rank,
    pub pages: Vec<P>,
    pub index: usize,
}

impl fmt::Display for Unfit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Unfit::Crowded => "there are more windows than a desktop may have",
            Unfit::Order => "the tree does not hold each window once",
            Unfit::Above => "a window begins above its application",
            Unfit::Twice => "a page stands twice",
            Unfit::Points => "a list does not point at the one page it shows",
            Unfit::Habits => "a line between two kinds of page has two places",
        })
    }
}

impl std::error::Error for Unfit {}
