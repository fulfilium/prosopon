//! The shared parts of a state, while they run: [`Live`].
//!
//! A [`Live`] is a machine from messages to what is known. It starts from a replica, a [`Msg`] takes it on, and it is
//! read in three ways: [`Live::known`], [`Live::sources`] and [`Live::unanswered`]. It has no act, no
//! view, no effect and no clock, because none of those is shared, so whoever writes gives the instant. A page is this
//! with an act and a view ([`crate::page::Paged`]). A program whose shared parts exist in some of its cases only holds
//! it as a field of those cases.
//!
//! The law of such a case. Let `i` put a `Live` into the case, and let `j`, `k` and `l` put its messages, slots and
//! sources into the program's own:
//!
//! ```text
//! step (i t) (j m)  = i (step t m)
//! sources (i t)     = map k l (sources t)
//! unanswered (i t)  = unanswered t
//! ```
//!
//! and `j m` changes nothing in a state that has no `Live`. [`Subs::map`] is the map of the second line.
//!
//! **Another `Live` in the same case.** A handle belongs to the slot that asked. [`Asks::stop`] forgets the slot, and
//! [`Asks::resolve`] then finds nothing at its handle, so what was asked for one talk cannot reach the next one, when
//! the two have different slots. The holders of two talks can have equal names, so `k` says which talk it is:
//! `Slot::Talk(TalkId, live::Slot)` and not `Slot::Talk(live::Slot)`.
//!
//! [`Asks::stop`]: crate::asks::Asks::stop
//! [`Asks::resolve`]: crate::asks::Asks::resolve
//!
//! Nothing outside holds a write that it could send, because the replica is private:
//!
//! ```compile_fail,E0616
//! use viewtree::live::Live;
//! use viewtree::replica::Store;
//! use viewtree::state::Shared;
//!
//! // A host, or a page, that tried to post a write itself would need the store's letters that carry it.
//! fn post<S: Shared>(live: &Live<S>) -> Vec<<S::Store as Store>::Letter> {
//!     S::store(&live.0.as_ref().unwrap().replica).letters().unwrap().into_values().collect()
//! }
//! ```

use std::collections::{BTreeMap, BTreeSet};

use crate::gap::offline;
use crate::replica::{self, Reach, Store};
use crate::state::{Change, Holder, Known, ObjectKey, Parts, Shared, Standing, Undoable, Update};
use crate::subs::Subs;

/// The letter to send to a holder and the readings to ask it for, answered with what is lacking here, or, while the
/// holder is out of reach, a wait for the network. A letter with no write in it is a read of what the holder has, so that
/// what other devices write is heard.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "host", derive(serde::Serialize, ts_rs::TS))]
#[cfg_attr(feature = "host", serde(tag = "type"))]
pub enum Syncing<L> {
    Send { letter: L, readings: Vec<String> },
    Wait,
}

/// The offer to undo the newest undoable writes, in the words given with them.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "host", derive(serde::Serialize, ts_rs::TS))]
#[cfg_attr(feature = "host", serde(tag = "type"))]
pub struct Undo {
    pub words: String,
}

/// What the shared parts listen to: a holder of the store, or a press on Undo.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "host", derive(serde::Serialize, ts_rs::TS))]
#[cfg_attr(feature = "host", serde(untagged))]
pub enum Source<L> {
    Store(Telling<L>),
    Undo(Undo),
}

/// What to say to one holder of the store.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "host", derive(serde::Serialize, ts_rs::TS))]
pub struct Telling<L> {
    pub holder: Holder,
    #[cfg_attr(feature = "host", serde(flatten))]
    pub syncing: Syncing<L>,
}

/// What the source of a holder says.
#[derive(Debug, Clone, PartialEq)]
pub enum Heard<A> {
    /// The holder answered.
    Took(A),
    /// The holder did not answer.
    Unreached,
    /// The holder answered that it will not, in these words.
    Refused(String),
    /// The network is back.
    Online,
}

/// A source that the shared parts listen to: what a holder says, or a press on the Undo of the writes of those names.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Slot {
    Store(Holder),
    Undo(Vec<ObjectKey>),
}

/// What happens to the shared parts.
pub enum Msg<S: Shared> {
    /// The person changes something, at this instant.
    Write(Update<S>, u64),
    /// The person takes back the writes that are offered, at this instant.
    Undo(u64),
    Heard(Holder, Heard<<S::Store as Store>::Answer>),
}

// By hand, here and below: a derive would ask `S` itself to be `Clone`.
impl<S: Shared> Clone for Msg<S> {
    fn clone(&self) -> Self {
        match self {
            Self::Write(update, at) => Self::Write(update.clone(), *at),
            Self::Undo(at) => Self::Undo(*at),
            Self::Heard(from, heard) => Self::Heard(from.clone(), heard.clone()),
        }
    }
}

/// The newest undoable writes, and the store's name for each.
#[derive(Clone)]
struct Offered<W> {
    keys: Vec<ObjectKey>,
    undoable: Undoable<W>,
}

struct Running<S: Shared> {
    known: Known<S>,
    replica: S::Replica,
    /// The holders that cannot be reached.
    away: BTreeSet<Holder>,
    /// The person's writes that have not settled.
    unanswered: BTreeSet<ObjectKey>,
    /// The person's writes that the device has.
    kept: BTreeSet<ObjectKey>,
    /// Why the device took nothing when it was last asked, while it lacks one of them.
    unkept: Option<String>,
    /// What each holder is told, kept with the reading it was made with.
    telling: BTreeMap<Holder, Syncing<<S::Store as Store>::Letter>>,
    /// What the person can undo; `None` once it no longer stands.
    offered: Option<Offered<S::Write>>,
}

impl<S: Shared> Clone for Running<S> {
    fn clone(&self) -> Self {
        Self {
            known: self.known.clone(),
            replica: self.replica.clone(),
            away: self.away.clone(),
            unanswered: self.unanswered.clone(),
            kept: self.kept.clone(),
            unkept: self.unkept.clone(),
            telling: self.telling.clone(),
            offered: self.offered.clone(),
        }
    }
}

/// The shared parts of a state, while they run, or the words of the replica that failed. After a failure nothing more is
/// read or sent.
pub struct Live<S: Shared>(Result<Running<S>, String>);

impl<S: Shared> Clone for Live<S> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<S: Shared> Live<S> {
    #[must_use]
    pub fn start(replica: S::Replica) -> Self {
        let mut running = Running {
            known: Default::default(),
            replica,
            away: BTreeSet::new(),
            unanswered: BTreeSet::new(),
            kept: BTreeSet::new(),
            unkept: None,
            telling: BTreeMap::new(),
            offered: None,
        };
        Self(running.refresh().map(|()| running))
    }

    pub fn step(&mut self, msg: Msg<S>) {
        match msg {
            Msg::Write(update, at) => self.write(update, |_| at),
            Msg::Undo(at) => self.run(|running| running.undo(at)),
            Msg::Heard(from, heard) => self.run(|running| running.heard(from, heard)),
        }
    }

    /// As [`Msg::Write`], for a program whose clock is one of the parts: `now` reads it before each change, so a write
    /// after a reading of the clock is sealed at that reading.
    pub(crate) fn write(&mut self, update: Update<S>, now: impl Fn(&Known<S>) -> u64) {
        self.run(|running| running.write(update, now));
    }

    fn run(&mut self, step: impl FnOnce(&mut Running<S>) -> Result<(), String>) {
        if let Ok(running) = &mut self.0
            && let Err(words) = step(running)
        {
            self.0 = Err(words);
        }
    }

    /// What is read of the state.
    ///
    /// # Errors
    /// The replica failed, in these words.
    pub fn known(&self) -> Result<&Known<S>, &str> {
        match &self.0 {
            Ok(running) => Ok(&running.known),
            Err(words) => Err(words),
        }
    }

    /// What to listen to: each holder that the store speaks to, and the Undo that is offered.
    #[must_use]
    pub fn sources(&self) -> Subs<Slot, Source<<S::Store as Store>::Letter>> {
        self.0.iter().flat_map(Running::sources).collect()
    }

    /// The person's writes that have not settled.
    #[must_use]
    pub fn unanswered(&self) -> BTreeSet<ObjectKey> {
        self.0
            .as_ref()
            .map_or_else(|_| BTreeSet::new(), |running| running.unanswered.clone())
    }

    /// The words for the foot of a page: what the person has to know of writes that wait.
    pub(crate) fn waits(&self) -> Option<&str> {
        self.0.as_ref().ok().and_then(Running::waits)
    }
}

impl<S: Shared> Running<S> {
    /// The connection is to the others. A device that keeps nothing says so in `unkept`.
    fn reach(&self) -> Reach {
        let others = |holder: &Holder| match holder {
            Holder::Device => false,
            Holder::Other(_) => true,
        };
        if self.away.iter().any(others) {
            Reach::Offline
        } else {
            Reach::Online
        }
    }

    /// That the device cannot keep a write speaks before all else, because the person can lose it.
    fn waits(&self) -> Option<&str> {
        self.unkept.as_deref().or_else(|| match self.reach() {
            Reach::Online => None,
            Reach::Offline => offline(&self.unanswered, &self.kept),
        })
    }

    fn sources(&self) -> impl Iterator<Item = (Slot, Source<<S::Store as Store>::Letter>)> {
        let told = self.telling.iter().map(|(holder, syncing)| {
            let (holder, syncing) = (holder.clone(), syncing.clone());
            let slot = Slot::Store(holder.clone());
            (slot, Source::Store(Telling { holder, syncing }))
        });
        let undo = self.offered.as_ref().map(|offered| {
            let words = offered.undoable.words.clone();
            (
                Slot::Undo(offered.keys.clone()),
                Source::Undo(Undo { words }),
            )
        });
        told.chain(undo)
    }

    /// Reads the shared parts again from the replica, what to send, and whether the undoable writes still stand.
    fn refresh(&mut self) -> Result<(), String> {
        let reach = self.reach();
        let store = S::store(&self.replica);
        let writes = replica::Writes::of(store)?;
        S::read(&self.replica, &writes, &mut self.known, reach)?;
        self.offered = self.offered.take().filter(|offered| {
            writes.stand(&offered.keys, |write| offered.undoable.touched_by(write))
        });
        self.unanswered = writes.that(|standing| !standing.settled());
        self.kept = writes.that(Standing::kept);
        let lost = !writes.that(|standing| !standing.saved()).is_empty();
        self.unkept = self.unkept.take().filter(|_| lost);
        let tell = |(holder, letter)| {
            let syncing = if self.away.contains(&holder) {
                Syncing::Wait
            } else {
                let readings = match holder {
                    // The device computes nothing.
                    Holder::Device => Vec::new(),
                    Holder::Other(_) => S::readings(&self.replica),
                };
                Syncing::Send { letter, readings }
            };
            (holder, syncing)
        };
        self.telling = store.letters()?.into_iter().map(tell).collect();
        Ok(())
    }

    fn seal(&mut self, write: &S::Write, at: u64) -> Result<ObjectKey, String> {
        S::store_mut(&mut self.replica).seal(write, at)
    }

    fn write(
        &mut self,
        Update(changes): Update<S>,
        now: impl Fn(&Known<S>) -> u64,
    ) -> Result<(), String> {
        let mut sealed = false;
        for change in changes {
            let at = now(&self.known);
            match change {
                Change::Event(event) => match S::shared_event(&event) {
                    Some(write) => {
                        self.seal(write, at)?;
                        sealed = true;
                    }
                    None => <S as Parts>::apply(&mut self.known, &event),
                },
                Change::Undoable(undoable) => {
                    let keys = undoable
                        .writes
                        .iter()
                        .map(|(write, _)| self.seal(write, at))
                        .collect::<Result<_, _>>()?;
                    self.offered = Some(Offered { keys, undoable });
                    sealed = true;
                }
            }
        }
        // What wrote nothing, such as a typed letter, changes nothing that is read from the store.
        if sealed { self.refresh() } else { Ok(()) }
    }

    fn undo(&mut self, at: u64) -> Result<(), String> {
        let undone = self.offered.take().map(|offered| offered.undoable.writes);
        for (_, inverse) in undone.into_iter().flatten().rev() {
            self.seal(&inverse, at)?;
        }
        self.refresh()
    }

    fn heard(
        &mut self,
        from: Holder,
        heard: Heard<<S::Store as Store>::Answer>,
    ) -> Result<(), String> {
        let reach = match heard {
            // The holder answered. An answer the replica cannot take is read as no answer, so the source waits and
            // sends again, and the replica keeps what it held.
            Heard::Took(answer) => match S::join(&mut self.replica, &from, &answer) {
                Ok(()) => Reach::Online,
                Err(_) => Reach::Offline,
            },
            Heard::Online => Reach::Online,
            Heard::Unreached => Reach::Offline,
            Heard::Refused(words) => {
                if from == Holder::Device {
                    self.unkept = Some(words);
                }
                Reach::Offline
            }
        };
        match reach {
            Reach::Online => self.away.remove(&from),
            Reach::Offline => self.away.insert(from),
        };
        self.refresh()
    }
}
