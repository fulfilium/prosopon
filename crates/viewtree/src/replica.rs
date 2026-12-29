//! What the tab holds of a store and of each shared part written to it, and what a part's reading is.
//!
//! A shared part's value is `f(S at H)`: a pure function of the store at a set of heads. The tab holds the store's
//! objects and the person's own writes once, in a [`Store`]. Each shared part holds who computes its `f`
//! ([`Computes`]): the tab, by folding what it holds at its own heads, or the server, whose newest [`Answered`] the tab
//! keeps. Either way the part reads the value at its heads, with [`Part::apply`] of each own write those heads do not
//! cover, and the [`Standing`] of each own write.
//!
//! Heads are `At.read`: a map from a store's name to its head hashes.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Debug;

use crate::state::{Holder, KnownPart, ObjectKey, Part, Said, Standing, Wait, Writers, Written};

/// A map from a store's name to the names of its heads.
pub type Heads = BTreeMap<String, Vec<String>>;

/// The history that a write is made over, and the person's own writes that nobody refused, with what all of these rest
/// on. What else is held is not claimed as seen.
#[derive(Debug, Clone, Copy)]
pub enum Over<'a> {
    /// What the page shows stands at these heads. A part of a store can lack some of them, and the write is then made
    /// over what it holds of them.
    Screen(&'a Heads),
    /// Heads that the write names, such as those of a row that was drawn elsewhere. The store holds each in its history,
    /// or it writes nothing.
    Named(&'a Heads),
}

/// Whether every other holder answered the last send.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Network {
    Online,
    Offline,
}

/// What an answer was to its holder's letter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Joined {
    /// The holder took the letter that it was given.
    Took,
    /// The holder brought something, which says nothing of the letter.
    Brought,
}

/// How a wait ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    /// The writes go out.
    Out,
    /// The person took them back.
    Back,
}

/// The store's objects as the tab holds them, the person's own writes among them, and what each holder has said that it
/// has.
pub trait Store: Clone {
    /// A write as the page makes it.
    type Event: Clone + PartialEq + Debug;
    /// What the tab says to a holder.
    type Letter: Clone + PartialEq;
    /// What a holder says.
    type Answer: Clone;
    /// Writes `event` at `at` ms on the page's clock over the history that `over` says, and names the write.
    ///
    /// # Errors
    /// The event has no write the store could take, or a head that `over` names is not in what the store holds.
    fn seal(&mut self, event: &Self::Event, at: u64, over: Over<'_>) -> Result<ObjectKey, String>;
    /// Writes `events` as [`Store::seal`] does, and holds them back: every holder but the device hears of them when the
    /// wait is over. All of them end together, and what is given names the wait.
    ///
    /// # Errors
    /// As for [`Store::seal`]. None of them is written.
    fn hold(
        &mut self,
        events: &[Self::Event],
        at: u64,
        over: Over<'_>,
        wait: &Wait,
    ) -> Result<ObjectKey, String>;
    /// The waits that the person can still end by taking the writes back.
    fn waits(&self) -> Vec<(ObjectKey, Wait)>;
    /// Asks for this end of a wait. The first end that the device hears of is the end, from whichever tab, so it can be
    /// another one.
    ///
    /// # Errors
    /// What is held has no honest reading.
    fn end(&mut self, wait: &ObjectKey, end: End) -> Result<(), String>;
    /// No device takes anything, so a wait that it does not have ends without it.
    ///
    /// # Errors
    /// What is held has no honest reading.
    fn alone(&mut self) -> Result<(), String>;
    /// What to say to each holder that the store speaks to, by what the tab holds and what that holder last said. The
    /// holders are the same for as long as the store lives. A holder is told again when its letter changes.
    ///
    /// # Errors
    /// What is held has no honest reading.
    fn letters(&self) -> Result<BTreeMap<Holder, Self::Letter>, String>;
    /// Whether the holder that `letter` is for has to take anything of it. A letter that gives nothing only asks what the
    /// holder has.
    fn gives(letter: &Self::Letter) -> bool;
    /// Takes in what `from` said, and says what that was to its letter. The order of the answers, and one that comes again,
    /// change nothing that is read.
    ///
    /// # Errors
    /// The answer is not one this store can take, and the store is as it was.
    fn join(&mut self, from: &Holder, answer: &Self::Answer) -> Result<Joined, String>;
    /// The person's own writes, in order. Each comes after the writes it was made over, and two that neither was
    /// made over come in the order of their instants. [`Own::at`] does
    /// not say this order: it is zero at every write from before the page opened.
    ///
    /// # Errors
    /// What is held has no honest reading.
    fn own(&self) -> Result<Vec<Own<Self::Event>>, String>;
    /// The heads of everything the tab holds that no holder has refused.
    ///
    /// # Errors
    /// What is held has no honest reading.
    fn heads(&self) -> Result<Heads, String>;
    /// Those of `names` that are held in the history of `heads`, the heads among it.
    ///
    /// # Errors
    /// What is held has no honest reading.
    fn under(
        &self,
        heads: &Heads,
        names: &BTreeSet<ObjectKey>,
    ) -> Result<BTreeSet<ObjectKey>, String>;
    /// What was written in the history of `new` and not in the history of `old`.
    ///
    /// # Errors
    /// What is held has no honest reading.
    fn since(&self, old: &Heads, new: &Heads) -> Result<Since<Self::Event>, String>;
}

/// The events between two heads, each after those it was made over.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Since<E> {
    /// Each was made over everything that was written before it about the same thing. Events about two things may stand
    /// here in any order, because a part whose [`Writers`] is not `One` promises that they give the same value in either.
    Over(Vec<E>),
    /// One of them was made at the same time as another write about the same thing.
    Apart(Vec<E>),
    /// The history of the new heads lacks a part of the old one, or the tab does not hold all of what is new.
    Unknown,
}

/// One of the person's own writes: its name, when it was sealed on the page's clock, what it says, where it stands, and the
/// wait that it is in.
#[derive(Debug, Clone, PartialEq)]
pub struct Own<E> {
    pub key: ObjectKey,
    pub at: u64,
    pub event: E,
    pub standing: Standing,
    /// The name that [`Store::waits`] lists its wait under, and none when it lists none.
    pub wait: Option<ObjectKey>,
}

/// A store that holds the page's own facts too, which only the device is told.
pub trait Keeps: Store {
    /// All of them, as one value.
    type Facts;
    fn facts(&self) -> &Self::Facts;
    /// Facts in another order, or one that comes again, change nothing that is read.
    fn learn(&mut self, facts: Self::Facts);
}

/// A store whose objects the tab can fold into `P`'s value.
pub trait Folds<P: Part<Event = Self::Event>>: Store {
    /// `f` over what the tab holds. Where a holder told the tab of a part of what came later, it is `f` over what the tab
    /// held when it held the whole, and `None` where it never did: a part is not shown as the whole.
    ///
    /// # Errors
    /// What is held has no honest reading.
    fn fold(&self) -> Result<Option<Answered<P::Value>>, String>;
}

/// A store whose answers carry values of `P` that the server computes.
pub trait Answers<P: Part<Event = Self::Event>>: Store {
    /// What `answer` says of `reading`. `None` where `answer` is from a holder that computes no value.
    ///
    /// # Errors
    /// The answer holds a value for `reading` that is not one of `P`.
    fn answered(answer: &Self::Answer, reading: &str)
    -> Result<Option<Computed<P::Value>>, String>;
}

/// A value, and the heads it was computed at.
#[derive(Debug, Clone, PartialEq)]
pub struct Answered<V> {
    pub heads: Heads,
    pub value: V,
}

/// The newest value the server computed for a part.
#[derive(Debug, Clone, PartialEq)]
pub enum Newest<V> {
    /// None has come.
    Unheard,
    /// No answer has come since that stands at anything more.
    Current(Answered<V>),
    /// An answer without this value has come since, at heads that this one's do not cover, or one after which the store
    /// holds a write of the page's that a holder has and that this one's do not cover.
    Behind(Answered<V>),
}

/// How a store gives a part's value from what the tab holds, as [`Folds::fold`].
type Folding<S, V> = fn(&S) -> Result<Option<Answered<V>>, String>;

/// How a store finds the answer to one reading in what the store of record sent.
type Answering<S, V> = fn(&<S as Store>::Answer, &str) -> Result<Option<Computed<V>>, String>;

/// What an answer says of one part.
#[derive(Debug, Clone, PartialEq)]
pub struct Computed<V> {
    /// The heads it was computed at.
    pub heads: Heads,
    /// Of what the answer brings: the last objects that the holder had when it answered before.
    pub before: Heads,
    /// The part's value at `heads`, if the answer holds it.
    pub value: Option<V>,
}

/// Which objects a page needs of a store.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
#[cfg_attr(
    feature = "host",
    derive(serde::Serialize, serde::Deserialize, ts_rs::TS)
)]
#[cfg_attr(feature = "host", serde(rename_all = "lowercase"))]
pub enum Holds {
    /// What was written about each thing that a value shows ([`Part::shows`]), or that has something new.
    #[default]
    Shown,
    /// All of them, because the tab folds them.
    Everything,
}

/// What a page asks a holder for beside its letter.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[cfg_attr(
    feature = "host",
    derive(serde::Serialize, serde::Deserialize, ts_rs::TS)
)]
pub struct Needs {
    /// The names of the values to compute.
    pub readings: Vec<String>,
    pub holds: Holds,
}

impl Needs {
    /// No value, and all the objects.
    #[must_use]
    pub fn everything() -> Self {
        Self {
            readings: Vec::new(),
            holds: Holds::Everything,
        }
    }

    /// What two parts of one page need.
    #[must_use]
    pub fn and(mut self, other: Self) -> Self {
        self.readings.extend(other.readings);
        self.holds = self.holds.max(other.holds);
        self
    }
}

/// Who computes a shared part's `f`, chosen once when the page starts.
pub enum Computes<S: Store, P: Part<Event = S::Event>> {
    /// The tab folds what it holds.
    Tab { fold: Folding<S, P::Value> },
    /// The server answers the reading of this name, and the tab keeps the newest answer.
    Server {
        reading: &'static str,
        answered: Answering<S, P::Value>,
        newest: Newest<P::Value>,
    },
}

// By hand: a derive would ask `S` and the marker `P` themselves to be `Clone`.
impl<S: Store, P: Part<Event = S::Event>> Clone for Computes<S, P> {
    fn clone(&self) -> Self {
        match self {
            Self::Tab { fold } => Self::Tab { fold: *fold },
            Self::Server {
                reading,
                answered,
                newest,
            } => Self::Server {
                reading,
                answered: *answered,
                newest: newest.clone(),
            },
        }
    }
}

/// What a part reads: the value at `at`, with the person's own writes `at` does not cover applied, and where each own
/// write stands.
pub struct Reading<P: Part> {
    pub value: P::Value,
    /// The heads the value stands at; `None` while no answer has come, or while the tab holds a part of the store.
    pub at: Option<Heads>,
    /// The own writes by the row they are about, each row's in the order they were made in.
    pub own: BTreeMap<P::Key, Vec<(ObjectKey, Written)>>,
}

/// The person's own writes, oldest first.
pub struct Writes<E>(Vec<Own<E>>);

impl<E> Writes<E> {
    /// # Errors
    /// What the store holds has no honest reading.
    pub fn of<S: Store<Event = E>>(store: &S) -> Result<Self, String> {
        Ok(Self(store.own()?))
    }

    /// The names of the writes whose standing satisfies `is`.
    pub(crate) fn that(&self, is: impl Fn(&Standing) -> bool) -> BTreeSet<ObjectKey> {
        let own = self.0.iter().filter(|own| is(&own.standing));
        own.map(|own| own.key.clone()).collect()
    }

    /// Whether the writes named `keys` stand: no holder refused one of them, and no later write satisfies `over`.
    pub(crate) fn stand(&self, keys: &[ObjectKey], over: impl Fn(&E) -> bool) -> bool {
        self.0
            .iter()
            .skip_while(|own| !keys.contains(&own.key))
            .all(|own| {
                if keys.contains(&own.key) {
                    own.standing.refused().is_none()
                } else {
                    !over(&own.event)
                }
            })
    }
}

impl<S: Store, P: Part<Event = S::Event>> Computes<S, P> {
    /// Read by the tab from what it holds: loading only where it holds a part of the store, until it holds the rest.
    #[must_use]
    pub fn tab() -> Self
    where
        S: Folds<P>,
    {
        Self::Tab { fold: S::fold }
    }

    /// Read by the server as `reading`: loading until it answers.
    #[must_use]
    pub fn server(reading: &'static str) -> Self
    where
        S: Answers<P>,
    {
        Self::Server {
            reading,
            answered: S::answered,
            newest: Newest::Unheard,
        }
    }

    /// The part's reading over what the store holds.
    ///
    /// # Errors
    /// What the store holds has no honest reading.
    pub fn read(&self, store: &S, writes: &Writes<S::Event>) -> Result<Reading<P>, String> {
        let newest = match self {
            Self::Tab { fold } => fold(store)?,
            Self::Server { newest, .. } => match newest {
                Newest::Unheard => None,
                Newest::Current(answer) | Newest::Behind(answer) => Some(answer.clone()),
            },
        };
        let (value, at) = match newest {
            None => (
                over::<P>(P::Value::default(), &writes.0, &BTreeSet::new()),
                None,
            ),
            Some(Answered { heads, value }) => {
                let own = writes.that(|write| write.refused().is_none());
                let under = store.under(&heads, &own)?;
                (over::<P>(value, &writes.0, &under), Some(heads))
            }
        };
        let mut own: BTreeMap<P::Key, Vec<(ObjectKey, Written)>> = BTreeMap::new();
        for write in &writes.0 {
            let written = Written {
                at: write.at,
                standing: write.standing.clone(),
                wait: write.wait.clone(),
            };
            let row = own.entry(P::key(&write.event)).or_default();
            row.push((write.key.clone(), written));
        }
        Ok(Reading { value, at, own })
    }

    /// What `answer` says of this part; none where the tab computes it.
    ///
    /// # Errors
    /// The answer holds a value for this part that is not one.
    pub fn answered(&self, answer: &S::Answer) -> Result<Option<Computed<P::Value>>, String> {
        match self {
            Self::Tab { .. } => Ok(None),
            Self::Server {
                reading, answered, ..
            } => answered(answer, reading),
        }
    }

    /// Keeps the value `said` holds for this part, unless the value kept strictly descends from it. A tab that holds
    /// a part of the store cannot always tell which of two is later; then it is the one that arrives. An answer
    /// without this value, at heads the value kept does not cover, moves the value kept on to those heads, by the events
    /// that came since. Where [`Part::apply`] does not say what they give, the value kept is behind.
    ///
    /// The value kept is behind also after an answer without it, the device's among them, that leaves outside its heads
    /// a write of the page's that a holder has said it has. A tab that holds a part of the store cannot tell whether the
    /// value counts that write: another tab may have sent it, and the server may have computed the value after it.
    ///
    /// # Errors
    /// What the store holds has no honest reading.
    pub fn heard(&mut self, store: &S, said: Option<Computed<P::Value>>) -> Result<(), String> {
        let Self::Server { newest, .. } = self else {
            return Ok(());
        };
        let brought = said.as_ref().is_some_and(|said| said.value.is_some());
        if let Some(said) = said {
            Self::take(newest, store, said)?;
        }
        if !brought && let Newest::Current(answer) = newest {
            let had = Writes::of(store)?.that(|write| {
                let had = write
                    .others
                    .iter()
                    .any(|(_, said)| matches!(said, Said::Has));
                had && write.refused().is_none()
            });
            if store.under(&answer.heads, &had)? != had {
                *newest = Newest::Behind(answer.clone());
            }
        }
        Ok(())
    }

    /// Keeps in `newest` the value of `said` or of the answers before it, as [`Self::heard`] says.
    fn take(
        newest: &mut Newest<P::Value>,
        store: &S,
        said: Computed<P::Value>,
    ) -> Result<(), String> {
        let Computed {
            heads,
            before,
            value,
        } = said;
        let descends = |new: &Heads, old: &Heads| {
            let old = named(old);
            Ok::<_, String>(store.under(new, &old)? == old)
        };
        let covers = |old: &Answered<P::Value>| descends(&old.heads, &heads);
        let next = match (&*newest, value) {
            (Newest::Unheard, None) => return Ok(()),
            (Newest::Current(old) | Newest::Behind(old), None) => {
                if covers(old)? {
                    return Ok(());
                }
                let mut from = old.heads.clone();
                // A value that is behind stands at something older than `before`.
                if matches!(newest, Newest::Current(_)) {
                    stands(&mut from, Some(&before));
                }
                match onward::<S, P>(store, &old.value, &from, &heads)? {
                    Some(value) => Newest::Current(Answered { heads, value }),
                    None => Newest::Behind(old.clone()),
                }
            }
            (Newest::Current(old) | Newest::Behind(old), Some(_))
                if covers(old)? && !descends(&heads, &old.heads)? =>
            {
                return Ok(());
            }
            (Newest::Unheard | Newest::Current(_) | Newest::Behind(_), Some(value)) => {
                Newest::Current(Answered { heads, value })
            }
        };
        *newest = next;
        Ok(())
    }

    /// What to ask the server for. Its value: while no answer has come, or while the answer kept is behind.
    #[must_use]
    pub fn needs(&self) -> Needs {
        match self {
            Self::Tab { .. } => Needs::everything(),
            Self::Server {
                newest: Newest::Current(_),
                ..
            } => Needs::default(),
            Self::Server {
                reading,
                newest: Newest::Unheard | Newest::Behind(_),
                ..
            } => Needs {
                readings: vec![(*reading).to_owned()],
                holds: Holds::Shown,
            },
        }
    }
}

/// Adds what a part stands at to what a page stands at.
pub fn stands(page: &mut Heads, part: Option<&Heads>) {
    for (store, heads) in part.into_iter().flatten() {
        let all = page.entry(store.clone()).or_default();
        all.extend_from_slice(heads);
    }
}

/// `value`, which stands at `old`, moved on to `new` by the events that came since. `None` where [`Part::apply`] does not
/// say what they give.
pub(crate) fn onward<S: Store, P: Part<Event = S::Event>>(
    store: &S,
    value: &P::Value,
    old: &Heads,
    new: &Heads,
) -> Result<Option<P::Value>, String> {
    let events = match (store.since(old, new)?, P::WRITERS) {
        (Since::Over(events), _) | (Since::Apart(events), Writers::Commute) => events,
        (Since::Apart(_), Writers::One | Writers::MultiValue) | (Since::Unknown, _) => {
            return Ok(None);
        }
    };
    let mut value = value.clone();
    for event in &events {
        P::apply(&mut value, event);
    }
    Ok(Some(value))
}

/// The objects that `heads` names, in every store.
fn named(heads: &Heads) -> BTreeSet<ObjectKey> {
    heads.values().flatten().cloned().map(ObjectKey).collect()
}

/// `value` with `apply` of each own write that is neither refused nor in `under`, oldest first.
fn over<P: Part>(
    mut value: P::Value,
    own: &[Own<P::Event>],
    under: &BTreeSet<ObjectKey>,
) -> P::Value {
    for write in own {
        if write.standing.refused().is_none() && !under.contains(&write.key) {
            P::apply(&mut value, &write.event);
        }
    }
    value
}

impl<P: Part> Reading<P> {
    /// What the page reads: the value at its heads, and where each own write stands.
    #[must_use]
    pub fn known(self, network: Network) -> KnownPart<P> {
        let Self { value, at, own } = self;
        KnownPart {
            value,
            at,
            own,
            network,
        }
    }
}
