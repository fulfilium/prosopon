//! The shared parts of a state, while they run: [`Live`].
//!
//! A [`Live`] is a circuit from messages to what is known. It starts from a replica, a [`Msg`] takes it on, and it is
//! read in four ways: [`Live::known`], [`Live::sources`], [`Live::unanswered`], and where each holder is
//! ([`Live::device`], [`Live::other`]). It has no act, no view, no effect and no clock, because none of those is shared,
//! so whoever writes gives the instant. A page is this with an act and a view ([`crate::page::Paged`]). A program whose
//! shared parts exist in some of its cases only holds it as a field of those cases.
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
//! **Another `Live` in the same case.** A handle belongs to the slot that asked. `asks::Asks::stop` forgets the slot, and
//! `asks::Asks::resolve` then finds nothing at its handle, so what was asked for one talk cannot reach the next one, when
//! the two have different slots. Two of them can have holders of one name, so `k` says which `Live` it is for:
//! `Slot::Room(RoomId, live::Slot)` and not `Slot::Room(live::Slot)`.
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
use std::convert::Infallible;
use std::marker::PhantomData;

use crate::gap::{UNREAD, Unkept, offline};
use crate::replica::{self, End, Heads, Joined, Keeps, Needs, Network, Store, Writes};
use crate::state::{
    Change, Holder, Known, ObjectKey, Parts, Place, Seen, Shared, Standing, Undoable, Update, Wait,
};
use crate::subs::Subs;

/// What to do with a holder.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "host", derive(serde::Serialize, ts_rs::TS))]
#[cfg_attr(feature = "host", serde(tag = "type"))]
pub enum Syncing<L> {
    /// Send the letter and say what the page needs; the answer has what is lacking here. A letter with no write in it is a
    /// read of what the holder has, so that what other devices write is heard.
    Send { letter: L, needs: Needs },
    /// Send nothing, because the holder refused this letter. Hear what it brings, and ask for a try as in a `Wait`.
    Listen {
        #[cfg_attr(feature = "host", serde(skip))]
        letter: L,
    },
    /// The holder is out of reach: wait for the network.
    Wait,
}

/// The offer to undo the newest undoable writes, in the words given with them.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "host", derive(serde::Serialize, ts_rs::TS))]
#[cfg_attr(feature = "host", serde(tag = "type"))]
pub struct Undo {
    pub words: String,
}

/// What the shared parts listen to: a holder of the store, a press on Undo, or the end of a wait.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "host", derive(serde::Serialize, ts_rs::TS))]
#[cfg_attr(feature = "host", serde(untagged))]
pub enum Source<L> {
    Store(Telling<L>),
    Undo(Undo),
    Waits(Wait),
}

/// What to say to one holder of the store.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "host", derive(serde::Serialize, ts_rs::TS))]
pub struct Telling<L> {
    pub holder: Holder,
    #[cfg_attr(feature = "host", serde(flatten))]
    pub syncing: Syncing<L>,
}

/// What the source of a holder says. `W` is why the holder can refuse.
#[derive(Debug, Clone, PartialEq)]
pub enum Heard<A, W> {
    /// The holder answered.
    Took(A),
    /// The holder answered with what does not read as an answer.
    Garbled,
    /// The holder did not answer.
    Unreached,
    /// The holder answered that it will not, and why.
    Refused(W),
    /// The network is back.
    Online,
}

#[cfg(feature = "host")]
impl<A: prodrome_json::FromJson, W> Heard<A, W> {
    /// An answer, from its JSON.
    #[must_use]
    pub fn read(answer: &[u8]) -> Self {
        prodrome_json::from_slice(answer).map_or(Self::Garbled, Self::Took)
    }
}

impl<A, W> Heard<A, W> {
    /// The same with the reason read as another; none when it does not read so.
    fn refused<V>(self, why: impl FnOnce(W) -> Option<V>) -> Option<Heard<A, V>> {
        Some(match self {
            Self::Took(answer) => Heard::Took(answer),
            Self::Garbled => Heard::Garbled,
            Self::Unreached => Heard::Unreached,
            Self::Refused(words) => Heard::Refused(why(words)?),
            Self::Online => Heard::Online,
        })
    }
}

/// Why something was refused, as a host says it before anybody knows which holder its source is for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    Unkept(Unkept),
    Words(String),
}

/// What one holder says, with the reasons that this holder can have: the device cannot refuse in the words of a server,
/// and a server has no browser that bars it.
#[derive(Debug, Clone, PartialEq)]
pub enum Spoken<A> {
    Device(Heard<A, Unkept>),
    Other(String, Heard<A, String>),
}

/// What was wrong with a holder. `W` is why it takes nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fault<W> {
    /// It did not answer.
    Away,
    /// It answered with what does not read, so what it has may be missing from what is read here.
    Garbled,
    /// It takes nothing of the letter that it has to take now. What it brings is still heard, and does not end this. It
    /// ends when the holder takes a letter, or when nothing is left to give it, such as after another tab gave it all.
    /// A later fault, such as a lost connection, takes its place.
    Refused(W),
}

/// Where a holder is, as a page reads it. From a fault to the holder's next answer it changes only when the person asks
/// for a try: one that nobody asked for reads as its fault.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reach<W> {
    /// Nothing has failed since it last answered, or since the shared parts began.
    Here,
    Failed(Fault<W>),
    /// The person asked for a try ([`Msg::Try`]) after this, and the holder has not answered.
    Trying(Fault<W>),
}

/// How a holder is spoken to, as its source last said it.
#[derive(Clone)]
enum Line<W> {
    Here,
    /// It is left alone until a try.
    Rests(Fault<W>),
    /// It is asked again after this, and the person did not ask for that. One that refused a letter is asked again at
    /// once when there is another letter.
    Retried(Fault<W>),
    /// The person asked for a try after this.
    Asked(Fault<W>),
}

impl<W> Line<W> {
    /// The line after its source said `heard`. `take` takes an answer. Any answer shows that a holder is there and can be
    /// read, and only one that took the letter takes back that it was refused.
    fn after<A>(self, heard: Heard<A, W>, take: impl FnOnce(A) -> Result<Joined, String>) -> Self {
        match heard {
            Heard::Took(answer) => match take(answer) {
                Ok(Joined::Took) => Self::Here,
                Ok(Joined::Brought) => match self.fault() {
                    Some(Fault::Refused(_)) => self,
                    Some(Fault::Away | Fault::Garbled) | None => Self::Here,
                },
                Err(_) => Self::Rests(Fault::Garbled),
            },
            Heard::Garbled => Self::Rests(Fault::Garbled),
            Heard::Unreached => Self::Rests(Fault::Away),
            Heard::Refused(why) => Self::Rests(Fault::Refused(why)),
            Heard::Online => self.retried(),
        }
    }

    /// The line once the letter is another. A refusal is of one letter, so the other one is sent at once, and why the
    /// holder took nothing stands until it takes one. When the other letter gives nothing, nothing is refused any more.
    fn told_another(self, gives: bool) -> Self {
        match self.fault() {
            Some(Fault::Refused(_)) if gives => self.retried(),
            Some(Fault::Refused(_)) => Self::Here,
            Some(Fault::Away | Fault::Garbled) | None => self,
        }
    }

    fn retried(self) -> Self {
        match self {
            Self::Rests(fault) => Self::Retried(fault),
            Self::Here | Self::Retried(_) | Self::Asked(_) => self,
        }
    }

    fn asked(self) -> Self {
        match self {
            Self::Here => Self::Here,
            Self::Rests(fault) | Self::Retried(fault) | Self::Asked(fault) => Self::Asked(fault),
        }
    }

    /// What was wrong when it last said something, also while it is asked again.
    fn fault(&self) -> Option<&Fault<W>> {
        match self {
            Self::Here => None,
            Self::Rests(fault) | Self::Retried(fault) | Self::Asked(fault) => Some(fault),
        }
    }

    fn reach(&self) -> Reach<W>
    where
        W: Clone,
    {
        match self {
            Self::Here => Reach::Here,
            Self::Rests(fault) | Self::Retried(fault) => Reach::Failed(fault.clone()),
            Self::Asked(fault) => Reach::Trying(fault.clone()),
        }
    }

    /// What to say to the holder there.
    fn syncing<L>(&self, letter: L, needs: Needs) -> Syncing<L> {
        match self {
            Self::Here | Self::Retried(_) | Self::Asked(_) => Syncing::Send { letter, needs },
            Self::Rests(Fault::Refused(_)) => Syncing::Listen { letter },
            Self::Rests(Fault::Away | Fault::Garbled) => Syncing::Wait,
        }
    }
}

/// A source that the shared parts listen to: what a holder says, a press on the Undo of the writes of those names, or
/// how the wait of that name ends.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Slot {
    Store(Holder),
    Undo(Vec<ObjectKey>),
    Waits(ObjectKey),
}

impl Slot {
    /// What the holder of this slot says when its source hears `heard`; none when the slot is not a holder's, or when the
    /// holder cannot refuse for that reason.
    #[must_use]
    pub fn hears<A>(self, heard: Heard<A, Refusal>) -> Option<Spoken<A>> {
        let holder = match self {
            Self::Store(holder) => holder,
            Self::Undo(_) | Self::Waits(_) => return None,
        };
        match holder {
            Holder::Device => heard
                .refused(|why| match why {
                    Refusal::Unkept(why) => Some(why),
                    Refusal::Words(_) => None,
                })
                .map(Spoken::Device),
            Holder::Other(name) => heard
                .refused(|why| match why {
                    Refusal::Words(words) => Some(words),
                    Refusal::Unkept(_) => None,
                })
                .map(|heard| Spoken::Other(name, heard)),
        }
    }
}

/// What happens to the shared parts.
pub enum Msg<S: Shared> {
    /// The person changes something, at this instant.
    Write(Update<S>, u64),
    /// The person takes back the writes that are offered, at this instant.
    Undo(u64),
    /// The wait of this name is over, or the person takes back the writes that waited.
    End(ObjectKey, End),
    /// The person asks for a try, now, of each holder that failed.
    Try,
    Heard(Spoken<<S::Store as Store>::Answer>),
}

// By hand, here and below: a derive would ask `S` itself to be `Clone`.
impl<S: Shared> Clone for Msg<S> {
    fn clone(&self) -> Self {
        match self {
            Self::Write(update, at) => Self::Write(update.clone(), *at),
            Self::Undo(at) => Self::Undo(*at),
            Self::End(wait, end) => Self::End(wait.clone(), *end),
            Self::Try => Self::Try,
            Self::Heard(spoken) => Self::Heard(spoken.clone()),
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
    device: Line<Unkept>,
    /// The other holders that have been heard.
    others: BTreeMap<String, Line<String>>,
    /// The person's writes that have not settled.
    unanswered: BTreeSet<ObjectKey>,
    /// The person's writes that a holder refused.
    refused: BTreeSet<ObjectKey>,
    /// The person's writes that the device has.
    kept: BTreeSet<ObjectKey>,
    /// The person's writes that no holder has.
    unsaved: BTreeSet<ObjectKey>,
    /// The person's writes that go out only when the device ends a wait that is over.
    held_back: BTreeSet<ObjectKey>,
    /// The heads that what the page shows stands at. A write is made over them, unless it names others.
    saw: replica::Heads,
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
            device: self.device.clone(),
            others: self.others.clone(),
            unanswered: self.unanswered.clone(),
            refused: self.refused.clone(),
            kept: self.kept.clone(),
            unsaved: self.unsaved.clone(),
            held_back: self.held_back.clone(),
            saw: self.saw.clone(),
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
            device: Line::Here,
            others: BTreeMap::new(),
            unanswered: BTreeSet::new(),
            refused: BTreeSet::new(),
            kept: BTreeSet::new(),
            unsaved: BTreeSet::new(),
            held_back: BTreeSet::new(),
            saw: replica::Heads::new(),
            telling: BTreeMap::new(),
            offered: None,
        };
        Self(running.refresh().map(|()| running))
    }

    /// These parts on the device where `before` ran, for a program that puts one talk in the place of another. The device
    /// is the same one, so what it last said stands until it takes a letter of these parts: a full phone does not become a
    /// new fault. Their letter is another than the one that it refused, so it is sent at once.
    #[must_use]
    pub fn on_the_device_of(mut self, before: &Self) -> Self {
        if let Ok(before) = &before.0 {
            self.run(|running| {
                let letters = S::store(&running.replica).letters()?;
                let letter = letters.get(&Holder::Device);
                let gives = letter.is_some_and(<S::Store as Store>::gives);
                running.device = before.device.clone().retried().told_another(gives);
                running.refresh()
            });
        }
        self
    }

    pub fn step(&mut self, msg: Msg<S>) {
        match msg {
            Msg::Write(update, at) => self.write(update, |_| at),
            Msg::Undo(at) => self.run(|running| running.undo(at)),
            Msg::End(wait, end) => self.run(|running| running.end(&wait, end)),
            Msg::Try => self.run(Running::asked),
            Msg::Heard(spoken) => self.run(|running| running.heard(spoken)),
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

    /// What to listen to: each holder that the store speaks to, the Undo that is offered, and each wait.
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

    /// The person's writes that a holder refused.
    #[must_use]
    pub fn refused(&self) -> BTreeSet<ObjectKey> {
        self.0
            .as_ref()
            .map_or_else(|_| BTreeSet::new(), |running| running.refused.clone())
    }

    /// Where this device is.
    ///
    /// # Errors
    /// The replica failed, in these words.
    pub fn device(&self) -> Result<Reach<Unkept>, &str> {
        match &self.0 {
            Ok(running) => Ok(running.device.reach()),
            Err(words) => Err(words),
        }
    }

    /// Where the other holder of this name is, which is `Here` before anything is heard of it.
    ///
    /// # Errors
    /// The replica failed, in these words.
    pub fn other(&self, name: &str) -> Result<Reach<String>, &str> {
        match &self.0 {
            Ok(running) => Ok(running.other(name).reach()),
            Err(words) => Err(words),
        }
    }

    /// The words for the foot of a page ([`crate::gap::pinned`]): what the person has to know of writes that wait.
    #[must_use]
    pub fn waits(&self) -> Option<&str> {
        self.0.as_ref().ok().and_then(Running::waits)
    }
}

/// No part of the store `S`: what a program without a view reads of it. It holds the store for the pages that do.
pub struct Unread<S>(PhantomData<fn() -> S>);

impl<S: Store> Parts for Unread<S> {
    type Known = ();
    type Event = Infallible;
    type Write = S::Event;

    fn place(event: &Infallible) -> Place {
        match *event {}
    }

    fn apply((): &mut (), event: &Infallible) {
        match *event {}
    }
}

impl<S: Store + Clone> Shared for Unread<S> {
    type Store = S;
    type Replica = S;

    fn shared_event(event: &Infallible) -> Option<&S::Event> {
        match *event {}
    }

    fn store(replica: &S) -> &S {
        replica
    }

    fn store_mut(replica: &mut S) -> &mut S {
        replica
    }

    /// Nobody sees anything.
    fn read(_: &S, _: &Writes<S::Event>, (): &mut (), _: Network) -> Result<Heads, String> {
        Ok(Heads::new())
    }

    fn join(replica: &mut S, from: &Holder, answer: &S::Answer) -> Result<Joined, String> {
        replica.join(from, answer)
    }

    /// The pages read what it holds, and it does not know what they show.
    fn needs(_: &S) -> Needs {
        Needs::everything()
    }
}

impl<S: Store + Clone> Live<Unread<S>> {
    /// The store, for what is told to the pages. A program with a view has no way to it.
    ///
    /// # Errors
    /// The replica failed, in these words.
    pub fn store(&self) -> Result<&S, &str> {
        match &self.0 {
            Ok(running) => Ok(&running.replica),
            Err(words) => Err(words),
        }
    }
}

impl<S: Shared> Live<S>
where
    S::Store: Keeps,
{
    /// The page's own facts.
    ///
    /// # Errors
    /// The replica failed, in these words.
    pub fn facts(&self) -> Result<&<S::Store as Keeps>::Facts, &str> {
        match &self.0 {
            Ok(running) => Ok(S::store(&running.replica).facts()),
            Err(words) => Err(words),
        }
    }

    /// The page learnt these too. The device is told them in one letter with all else that it lacks.
    pub fn learn(&mut self, facts: <S::Store as Keeps>::Facts) {
        self.run(|running| {
            S::store_mut(&mut running.replica).learn(facts);
            running.refresh()
        });
    }
}

impl<S: Shared> Running<S> {
    fn other(&self, name: &str) -> &Line<String> {
        self.others.get(name).unwrap_or(&Line::Here)
    }

    /// The connection is to the others, so a device that keeps nothing is not a lost one. Neither is a holder that
    /// refuses: it answered. A lost one is lost until it answers, also while it is asked again.
    fn network(&self) -> Network {
        let lost = |line: &Line<String>| match line.fault() {
            Some(Fault::Away | Fault::Garbled) => true,
            Some(Fault::Refused(_)) | None => false,
        };
        if self.others.values().any(lost) {
            Network::Offline
        } else {
            Network::Online
        }
    }

    /// What another holder said when it refused the letter, while a write waits.
    fn refusal(&self) -> Option<&str> {
        if self.unanswered.is_empty() {
            return None;
        }
        self.others.values().find_map(|line| match line.fault() {
            Some(Fault::Refused(words)) => Some(words.as_str()),
            Some(Fault::Away | Fault::Garbled) | None => None,
        })
    }

    /// What the device lost, or cannot keep, speaks before all else, then what another holder refused. Each stands until
    /// that holder answers, also while it is asked again.
    fn waits(&self) -> Option<&str> {
        match self.device.fault() {
            Some(Fault::Garbled) => Some(UNREAD),
            Some(Fault::Refused(why)) if !self.unsaved.is_empty() || !self.held_back.is_empty() => {
                Some(why.words())
            }
            Some(Fault::Away | Fault::Refused(_)) | None => {
                self.refusal().or_else(|| match self.network() {
                    Network::Online => None,
                    Network::Offline => offline(&self.unanswered, &self.kept),
                })
            }
        }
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
        let waits = S::store(&self.replica).waits().into_iter();
        let waits = waits.map(|(key, wait)| (Slot::Waits(key), Source::Waits(wait)));
        told.chain(undo).chain(waits)
    }

    /// Whether no device takes what it is given. One that is asked again after it refused may take it.
    fn alone(&self) -> Result<bool, String> {
        let letters = S::store(&self.replica).letters()?;
        Ok(!letters.contains_key(&Holder::Device)
            || matches!(self.device, Line::Rests(Fault::Refused(_))))
    }

    /// Reads the shared parts again from the replica, what to send, and whether the undoable writes still stand.
    fn refresh(&mut self) -> Result<(), String> {
        if self.alone()? {
            S::store_mut(&mut self.replica).alone()?;
        }
        let letters = S::store(&self.replica).letters()?;
        let told = |holder| match self.telling.get(holder) {
            Some(Syncing::Send { letter, .. } | Syncing::Listen { letter }) => Some(letter),
            Some(Syncing::Wait) | None => None,
        };
        for (holder, letter) in &letters {
            if told(holder).is_none_or(|told| told == letter) {
                continue;
            }
            let gives = <S::Store as Store>::gives(letter);
            match holder {
                Holder::Device => self.device = self.device.clone().told_another(gives),
                Holder::Other(name) => {
                    if let Some(line) = self.others.get_mut(name) {
                        *line = line.clone().told_another(gives);
                    }
                }
            }
        }

        let network = self.network();
        let store = S::store(&self.replica);
        let writes = replica::Writes::of(store)?;
        self.saw = S::read(&self.replica, &writes, &mut self.known, network)?;
        self.offered = self.offered.take().filter(|offered| {
            writes.stand(&offered.keys, |write| offered.undoable.touched_by(write))
        });
        self.unanswered = writes.that(|standing| !standing.settled());
        self.refused = writes.that(|standing| standing.refused().is_some());
        self.kept = writes.that(Standing::kept);
        self.unsaved = writes.that(|standing| !standing.saved());
        self.held_back = if store.waits().is_empty() {
            writes.that(Standing::waits)
        } else {
            BTreeSet::new()
        };
        let tell = |(holder, letter)| {
            let syncing = match &holder {
                // The device computes nothing.
                Holder::Device => self.device.syncing(letter, Needs::default()),
                Holder::Other(name) => self.other(name).syncing(letter, S::needs(&self.replica)),
            };
            (holder, syncing)
        };
        self.telling = letters.into_iter().map(tell).collect();
        Ok(())
    }

    fn seal(&mut self, write: &S::Write, at: u64, seen: &Seen) -> Result<ObjectKey, String> {
        S::store_mut(&mut self.replica).seal(write, at, seen.over(&self.saw))
    }

    fn write(
        &mut self,
        Update(changes): Update<S>,
        now: impl Fn(&Known<S>) -> u64,
    ) -> Result<(), String> {
        let mut sealed = false;
        for (seen, change) in changes {
            let at = now(&self.known);
            match change {
                Change::Event(event) => match S::shared_event(&event) {
                    Some(write) => {
                        self.seal(write, at, &seen)?;
                        sealed = true;
                    }
                    None => <S as Parts>::apply(&mut self.known, &event),
                },
                Change::Undoable(undoable) => {
                    let keys = undoable
                        .writes
                        .iter()
                        .map(|(write, _)| self.seal(write, at, &seen))
                        .collect::<Result<_, _>>()?;
                    self.offered = Some(Offered { keys, undoable });
                    sealed = true;
                }
                Change::Held(wait, writes) => {
                    S::store_mut(&mut self.replica).hold(
                        &writes,
                        at,
                        seen.over(&self.saw),
                        &wait,
                    )?;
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
            self.seal(&inverse, at, &Seen::Screen)?;
        }
        self.refresh()
    }

    fn end(&mut self, wait: &ObjectKey, end: End) -> Result<(), String> {
        S::store_mut(&mut self.replica).end(wait, end)?;
        self.refresh()
    }

    fn asked(&mut self) -> Result<(), String> {
        self.device = self.device.clone().asked();
        for line in self.others.values_mut() {
            *line = line.clone().asked();
        }
        self.refresh()
    }

    /// An answer that the replica cannot take changes nothing of what it held.
    fn heard(&mut self, spoken: Spoken<<S::Store as Store>::Answer>) -> Result<(), String> {
        match spoken {
            Spoken::Device(heard) => {
                let take = |answer| S::join(&mut self.replica, &Holder::Device, &answer);
                self.device = self.device.clone().after(heard, take);
            }
            Spoken::Other(name, heard) => {
                let was = self.other(&name).clone();
                let holder = Holder::Other(name.clone());
                let take = |answer| S::join(&mut self.replica, &holder, &answer);
                let line = was.after(heard, take);
                self.others.insert(name, line);
            }
        }
        self.refresh()
    }
}
