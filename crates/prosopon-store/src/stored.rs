//! A page's state over a shelf: the view parts live in the state, and the shared part is read from the shelf.

use viewtree::state::{Known, Parts, Update};

use crate::shelf::{Object, Reach, Shelf};
use crate::tasks::Tasks;

pub struct Stored<S: Parts<Shared = Tasks>> {
    pub known: Known<S>,
    shelf: Shelf,
}

impl<S: Parts<Shared = Tasks>> Clone for Stored<S> {
    fn clone(&self) -> Self {
        Self {
            known: self.known.clone(),
            shelf: self.shelf.clone(),
        }
    }
}

impl<S: Parts<Shared = Tasks>> Stored<S> {
    /// A state whose shared writes are `actor`'s, on a page whose clock read zero at `epoch` ms since 1970.
    #[must_use]
    pub fn on(actor: &str, epoch: u64) -> Self {
        Self {
            known: Known::<S>::default(),
            shelf: Shelf::empty(actor, epoch),
        }
    }

    /// The person's act, at `now` ms on the page's clock: the shared part's events are written to the shelf and
    /// every other part's are applied to the state.
    ///
    /// # Errors
    ///
    /// A write has no honest print or the shelf has no honest reading; the events before it have taken effect.
    pub fn run(&mut self, update: &Update<S>, now: u64) -> Result<(), String> {
        for event in &update.0 {
            match S::shared_event(event) {
                Some(shared) => self.shelf.write(shared, now)?,
                None => S::apply(&mut self.known, event),
            }
        }
        self.read()
    }

    /// Takes in what the store of record sent.
    ///
    /// # Errors
    ///
    /// The shelf has no honest reading of what it holds.
    pub fn join(&mut self, objects: Vec<Object>, heads: Vec<String>) -> Result<(), String> {
        self.shelf.join(objects, heads)?;
        self.read()
    }

    /// Whether the store can be reached, as the page last learned.
    ///
    /// # Errors
    ///
    /// The shelf has no honest reading of what it holds.
    pub fn reach(&mut self, reach: Reach) -> Result<(), String> {
        self.shelf.reach(reach);
        self.read()
    }

    /// The objects to send the store.
    ///
    /// # Errors
    ///
    /// The shelf has no honest reading of what it holds.
    pub fn outbox(&self) -> Result<Vec<Object>, String> {
        self.shelf.outbox()
    }

    fn read(&mut self) -> Result<(), String> {
        *S::shared(&mut self.known) = self.shelf.known()?;
        Ok(())
    }
}
