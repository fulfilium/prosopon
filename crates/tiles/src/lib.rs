//! One tree of pages, arranged for a viewport.
//!
//! `Tiles` holds the tree. Its root has the workspaces, and a workspace is a page or a row of panes
//! with a line between each two; a line has a place, and a pane has the room between its lines.
//! `act` changes the tree and reads no viewport. `arrange` answers what is drawn where on a
//! viewport. The page type `P` declares its kind, shape and pin through `Page`; a page with an
//! address (`Address`) also has `print`, `parse` and `follow`. `save` and `load` keep the tree as
//! plain values, for a host with no printed pages. Nothing here names a page.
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
mod place;
mod policy;
mod put;
mod px;
mod running;
mod saved;
mod switch;
mod tabs;
mod tree;
mod walk;

use std::cell::Cell;
use std::rc::Rc;

pub use act::{Act, Dir, act};
pub use address::{go, parse, print};
pub use arrange::arrange;
pub use arranged::{Arranged, At, Crumb, Divider, Opens, Placed, Pull, Row};
pub use entry::{Entry, entry};
pub use form::Unfit;
pub use home::follow;
pub use leaf::{Id, Leaf};
pub use measures::{Measures, RootRow};
pub use opening::Habit;
pub use page::{Address, Home, Page, Pin, Ratio, Shape, Share};
pub use panes::{Axis, Pane, Panes, Side, Sides};
pub use place::Place;
pub use policy::{Beside, Policy};
pub use px::{Px, Rect, Viewport};
pub use running::{Fate, Running, Wanted, kept};
pub use saved::{Saved, load, save};
pub use switch::switch;
pub use tabs::Tabs;
pub use tree::Tree;

/// The workspaces, and where the person last put a line between two kinds of page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tiles<P: Page> {
    pub(crate) root: Tabs<Tree<Leaf<P>>>,
    pub(crate) home: Rc<Tabs<Tree<P>>>,
    pub(crate) policy: Policy,
    pub(crate) habits: Vec<Habit<P::Kind>>,
    pub(crate) next: u64,
}

impl<P: Page> Tiles<P> {
    /// The tiles of `home`, which is also what an address leaves out (`print`), grown by
    /// `policy`. Refused unless `home` is well formed under it and names each workspace with its
    /// own page (`Unfit`).
    pub fn new(home: Tabs<Tree<P>>, policy: Policy) -> Result<Tiles<P>, Unfit> {
        form::named_apart(&home)?;
        form::check(&home, &home, &Page::pin, policy.bound())?;
        let next = Cell::new(0);
        let root = mint(&home, &next);
        Ok(Tiles {
            root,
            home: Rc::new(home),
            policy,
            habits: Vec::new(),
            next: next.get(),
        })
    }

    /// Whether the tree is well formed against its home; `new`, `act` and `parse` keep it so.
    pub fn check(&self) -> Result<(), Unfit> {
        form::check(
            &self.root,
            &self.home,
            &|l: &Leaf<P>| l.page().pin(),
            self.policy.bound(),
        )
    }

    /// The policy this lineage grows by, as `new` took it.
    #[must_use]
    pub fn policy(&self) -> Policy {
        self.policy
    }

    #[must_use]
    pub fn root(&self) -> &Tabs<Tree<Leaf<P>>> {
        &self.root
    }

    #[must_use]
    pub fn focused(&self) -> &Leaf<P> {
        self.root.focus.focused()
    }

    /// The declared home of the focused workspace: the page the root's crumb for it names.
    #[must_use]
    pub fn workspace(&self) -> P {
        let home = (*self.home).clone().select(self.root.index());
        home.focus.focused().clone()
    }

    /// Each workspace's declared home, in the root's order.
    pub(crate) fn homes(&self) -> impl Iterator<Item = &P> {
        self.home.iter().map(Tree::focused)
    }

    /// The page of the leaf `id`; `None` where no leaf of these tiles has that id.
    pub fn page(&self, id: Id) -> Option<&P> {
        self.root
            .iter()
            .flat_map(Tree::leaves)
            .find(|l| l.id() == id)
            .map(Leaf::page)
    }

    /// The leaf a host's key names (`Id::key`); `None` where no leaf of these tiles has it.
    #[must_use]
    pub fn by_key(&self, key: u64) -> Option<Id> {
        self.root
            .iter()
            .flat_map(Tree::leaves)
            .map(Leaf::id)
            .find(|id| id.key() == key)
    }

    /// A tree of pages as tiles of this lineage: same home and habits, ids from this counter on.
    pub(crate) fn grow(&self, root: &Tabs<Tree<P>>) -> Tiles<P> {
        let next = Cell::new(self.next);
        let root = mint(root, &next);
        Tiles {
            root,
            home: Rc::clone(&self.home),
            policy: self.policy,
            habits: self.habits.clone(),
            next: next.get(),
        }
    }

    /// The tiles with the focused workspace made by `f` from itself and the habits.
    pub(crate) fn on_workspace(
        self,
        f: impl FnOnce(Tree<Leaf<P>>, &[Habit<P::Kind>]) -> Tree<Leaf<P>>,
    ) -> Tiles<P> {
        let root = self.root.on_focus(|tree| f(tree, &self.habits));
        Tiles { root, ..self }
    }

    pub(crate) fn mint(&mut self, page: P) -> Leaf<P> {
        let leaf = Leaf::new(self.next, page);
        self.next = self.next.saturating_add(1);
        leaf
    }
}

fn mint<P: Clone>(root: &Tabs<Tree<P>>, next: &Cell<u64>) -> Tabs<Tree<Leaf<P>>> {
    let leaf = |p: &P| {
        let id = next.get();
        next.set(id.saturating_add(1));
        Leaf::new(id, p.clone())
    };
    root.clone().map(|_, tree| tree.map(&leaf))
}

/// What the walk, the open rule and the arrangement read of a leaf.
pub(crate) trait Tile {
    /// `None` for the ghost a probe opens.
    fn id(&self) -> Option<Id>;
    fn pin(&self) -> Pin;
    fn shape(&self) -> Shape;
}

impl<P: Page> Tile for Leaf<P> {
    fn id(&self) -> Option<Id> {
        Some(Leaf::id(self))
    }
    fn pin(&self) -> Pin {
        self.page().pin()
    }
    fn shape(&self) -> Shape {
        self.page().shape()
    }
}
