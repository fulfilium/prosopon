//! One desk of applications, arranged for a viewport.
//!
//! An application is a page that nothing opens, and the pages opened from it. `Desk` holds panes,
//! side by side or one above the other, and each pane holds a path: the pages you came through, in
//! order. It keeps the path of each application that no pane shows, so that `open` brings you back
//! to where you were. Between each two panes, and each two pages of a path, is a line, which has a
//! place. `act` changes the desk and reads no viewport. `arrange` answers what is drawn where on a
//! viewport. The page type `P` declares its kind and shape through `Page`, and where it is opened
//! from through `Home`; a page with an address (`Address`) also has `print` and `parse`. `save` and
//! `load` keep the desk as plain values. Nothing here names a page.
#![forbid(unsafe_code)]

mod act;
mod address;
mod arrange;
mod arranged;
mod entry;
mod escape;
mod form;
mod home;
mod leaf;
mod measures;
mod needs;
mod open;
mod opening;
mod page;
mod panes;
mod path;
mod place;
mod policy;
mod put;
mod px;
mod running;
mod saved;
mod tree;
mod walk;

use std::cell::Cell;

pub use act::{Act, Dir, act};
pub use address::{go, parse, print};
pub use arrange::{arrange, stands};
pub use arranged::{Arranged, At, Crumb, Divider, Opens, Placed, Pull, Row, Stands};
pub use entry::{Entry, entry};
pub use form::Unfit;
pub use home::application;
pub use leaf::{Id, Leaf};
pub use measures::Measures;
pub use open::open;
pub use opening::Habit;
pub use page::{Address, Home, Page, Ratio, Shape, Share};
pub use panes::{Axis, Pane, Panes, Side, Sides};
pub use path::Path;
pub use place::Place;
pub use policy::{Beside, Policy};
pub use px::{Px, Rect, Viewport};
pub use running::{Fate, Running, Wanted, kept};
pub use saved::{Saved, load, save};
pub use tree::Tree;

/// The panes, where you were in each application that no pane shows, and where the person last put a
/// line between two kinds of page. A page is once in a path, and an application has one path, on a
/// pane or kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Desk<P: Page> {
    pub(crate) panes: Tree<Leaf<P>>,
    pub(crate) left: Vec<Path<Leaf<P>>>,
    pub(crate) policy: Policy,
    pub(crate) habits: Vec<Habit<P::Kind>>,
    pub(crate) next: u64,
}

impl<P: Page> Desk<P> {
    /// The policy this desk grows by, as `new` took it.
    #[must_use]
    pub fn policy(&self) -> Policy {
        self.policy
    }

    #[must_use]
    pub fn panes(&self) -> &Tree<Leaf<P>> {
        &self.panes
    }

    /// Where you were in each application that no pane shows.
    #[must_use]
    pub fn left(&self) -> &[Path<Leaf<P>>] {
        &self.left
    }

    #[must_use]
    pub fn focused(&self) -> &Leaf<P> {
        self.panes.focused()
    }

    /// Every page that is on a pane or kept, those on a pane first.
    pub fn leaves(&self) -> impl Iterator<Item = &Leaf<P>> {
        let left = self.left.iter().flat_map(Path::pages);
        self.panes.leaves().into_iter().chain(left)
    }

    /// The page of the leaf `id`; `None` where no leaf of this desk has that id.
    pub fn page(&self, id: Id) -> Option<&P> {
        self.leaves().find(|l| l.id() == id).map(Leaf::page)
    }

    /// The leaf a host's key names (`Id::key`); `None` where no leaf of this desk has it.
    #[must_use]
    pub fn by_key(&self, key: u64) -> Option<Id> {
        self.leaves().map(Leaf::id).find(|id| id.key() == key)
    }

    /// The desk with `panes`. A page has the leaf that `stood` answers for it in its path, else one
    /// whose id is from this counter on.
    pub(crate) fn grow<'a>(
        &self,
        panes: &'a Tree<P>,
        stood: &impl Fn(&'a Path<P>, &P) -> Option<Leaf<P>>,
    ) -> Desk<P> {
        let next = Cell::new(self.next);
        Desk {
            panes: panes.each(&|path| {
                path.map(&|page| stood(path, page).unwrap_or_else(|| fresh(page, &next)))
            }),
            left: self.left.clone(),
            policy: self.policy,
            habits: self.habits.clone(),
            next: next.get(),
        }
    }

    pub(crate) fn minted(&mut self, path: &Path<P>) -> Path<Leaf<P>> {
        let next = Cell::new(self.next);
        let path = path.map(&|page| fresh(page, &next));
        self.next = next.get();
        path
    }

    pub(crate) fn mint(&mut self, page: P) -> Leaf<P> {
        let leaf = Leaf::new(self.next, page);
        self.next = self.next.saturating_add(1);
        leaf
    }

    /// The desk with `panes`, which an act made of its own. A path that this gives other room keeps
    /// each line of it that is still inside, and the rest open anew (`settled`).
    pub(crate) fn with(self, panes: Tree<Leaf<P>>) -> Desk<P>
    where
        P: Home,
    {
        Desk {
            panes: opening::settled(&self.habits, panes, &self.panes),
            ..self
        }
    }

    /// The desk with the pane at `steps` in focus.
    pub(crate) fn focus(self, steps: &[usize]) -> Desk<P> {
        Desk {
            panes: self.panes.focus(steps),
            ..self
        }
    }
}

impl<P: Home> Desk<P> {
    /// One pane, with the first page of the application of `page`.
    #[must_use]
    pub fn new(page: &P, policy: Policy) -> Desk<P> {
        Desk {
            panes: Tree::Path(Path::One(Leaf::new(0, application(page)))),
            left: Vec::new(),
            policy,
            habits: Vec::new(),
            next: 1,
        }
    }

    /// Whether the desk is well formed; `new`, `act`, `open`, `parse` and `load` keep it so.
    pub fn check(&self) -> Result<(), Unfit> {
        form::check(&self.panes, &self.left, &Leaf::page, self.policy.bound())
    }

    /// The steps to the pane that shows the application of `page`.
    pub(crate) fn shows(&self, page: &P) -> Option<Vec<usize>> {
        let app = application(page);
        self.panes
            .runs()
            .into_iter()
            .find_map(|run| match run.parts {
                tree::Parts::Panes(_) => None,
                tree::Parts::Pages(path) => {
                    (application(path.first().page()) == app).then_some(run.steps)
                }
            })
    }

    /// The path of the application of `page` as you left it, which goes from what is kept; its first
    /// page where nothing is.
    pub(crate) fn recalled(mut self, page: &P) -> (Desk<P>, Path<Leaf<P>>) {
        let app = application(page);
        let kept = self.left.iter();
        let mut firsts = kept.map(|path| application(path.first().page()));
        let path = if let Some(i) = firsts.position(|first| first == app) {
            self.left.remove(i)
        } else {
            Path::One(self.mint(app))
        };
        (self, path)
    }
}

fn fresh<P: Clone>(page: &P, next: &Cell<u64>) -> Leaf<P> {
    let id = next.get();
    next.set(id.saturating_add(1));
    Leaf::new(id, page.clone())
}

/// What the walk reads of a leaf.
pub(crate) trait Tile {
    /// `None` for the ghost a probe opens.
    fn id(&self) -> Option<Id>;
    fn shape(&self) -> Shape;
}

impl<P: Page> Tile for Leaf<P> {
    fn id(&self) -> Option<Id> {
        Some(Leaf::id(self))
    }
    fn shape(&self) -> Shape {
        self.page().shape()
    }
}
