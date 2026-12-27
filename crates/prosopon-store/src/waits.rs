//! The writes that wait before they go out, so that the person can take them back.
//!
//! The device keeps such writes under one root, a mark that names them, and not under roots of their own. So one change
//! of the device ends the wait: the mark goes and the writes get roots of their own, or the mark goes and the writes go
//! with it. The first end that the device hears of is the end, whichever tab asked for it.

use std::collections::{BTreeMap, BTreeSet};

use prodrome::event::Hash;
use viewtree::replica::End;
use viewtree::state::Wait;

/// Writes that wait together, or did.
#[derive(Clone)]
pub(crate) struct Held {
    pub(crate) wait: Wait,
    pub(crate) writes: BTreeSet<Hash>,
    pub(crate) stage: Stage,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stage {
    /// The person can still take them back.
    Open,
    /// This tab asks the device for this end, and another tab can have been first.
    Asked(End),
    Ended(End),
}

/// By the name of the mark.
#[derive(Clone, Default)]
pub(crate) struct Waits(BTreeMap<Hash, Held>);

impl Waits {
    pub(crate) fn iter(&self) -> impl Iterator<Item = (&Hash, &Held)> {
        self.0.iter()
    }

    /// A mark that is here stays as it is: the device can bring one again whose end is known.
    pub(crate) fn begin(&mut self, mark: Hash, held: Held) {
        self.0.entry(mark).or_insert(held);
    }

    /// The person, or the time, ends the wait of `mark` so, unless something did before.
    pub(crate) fn ask(&mut self, mark: &Hash, end: End) {
        if let Some(held) = self.0.get_mut(mark)
            && held.stage == Stage::Open
        {
            held.stage = Stage::Asked(end);
        }
    }

    /// The device holds `gone` no more. With a mark go its writes, unless they have roots of their own by now.
    pub(crate) fn went(&mut self, gone: &BTreeSet<Hash>) {
        for (mark, held) in &mut self.0 {
            if gone.contains(mark) {
                held.end(if held.writes.is_disjoint(gone) {
                    End::Out
                } else {
                    End::Back
                });
            }
        }
    }

    /// The writes that are to go out go out, where the device does not have the mark and takes nothing.
    pub(crate) fn alone(&mut self, kept: &BTreeSet<Hash>) {
        for (mark, held) in &mut self.0 {
            if held.stage == Stage::Asked(End::Out) && !kept.contains(mark) {
                held.end(End::Out);
            }
        }
    }

    /// The writes at the stages that `at` holds of.
    fn writes(&self, at: impl Fn(Stage) -> bool) -> BTreeSet<Hash> {
        let held = self.0.values().filter(|held| at(held.stage));
        held.flat_map(|held| held.writes.iter().copied()).collect()
    }

    /// Those that the person sees, and that no other holder hears of.
    pub(crate) fn waiting(&self) -> BTreeSet<Hash> {
        self.writes(|stage| match stage {
            Stage::Open | Stage::Asked(End::Out) => true,
            Stage::Asked(End::Back) | Stage::Ended(_) => false,
        })
    }

    /// Those that the person took back.
    pub(crate) fn back(&self) -> BTreeSet<Hash> {
        self.writes(|stage| match stage {
            Stage::Asked(End::Back) | Stage::Ended(End::Back) => true,
            Stage::Open | Stage::Asked(End::Out) | Stage::Ended(End::Out) => false,
        })
    }

    /// Those that no device has any more.
    pub(crate) fn lost(&self) -> BTreeSet<Hash> {
        self.writes(|stage| stage == Stage::Ended(End::Back))
    }

    /// Those that have no root of their own.
    pub(crate) fn marked(&self) -> BTreeSet<Hash> {
        self.writes(|stage| stage != Stage::Ended(End::Out))
    }
}

impl Held {
    /// The first end stays.
    fn end(&mut self, end: End) {
        self.stage = match self.stage {
            Stage::Open | Stage::Asked(_) => Stage::Ended(end),
            Stage::Ended(first) => Stage::Ended(first),
        };
    }
}
