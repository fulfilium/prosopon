//! What the tab holds of a store and of each shared part written to it, and what a part's reading is.
//!
//! A shared part's value is `f(S at H)`: a pure function of the store at a set of heads. The tab holds the store's
//! objects and the person's own writes once, in a [`Store`]. Each shared part holds who computes its `f`
//! ([`Computes`]): the tab, by folding what it holds at its own heads, or the server, whose newest [`Answered`] the tab
//! keeps. Either way the part reads the value at its heads, with [`Part::apply`] of each own write those heads do not
//! cover, and a gap for each own write the store of record's frontier does not cover.
//!
//! Heads are `At.read`: a map from a store's name to its head hashes.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Debug;

use crate::state::{Gap, KnownPart, ObjectKey, Part, Unsettled};

/// Whether the store of record answered the last send.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    Online,
    Offline,
}

/// The store's objects as the tab holds them, the person's own writes among them, and the store of record's frontier
/// as the tab has heard it.
pub trait Store: Clone {
    /// A write as the page makes it.
    type Event: Clone + PartialEq + Debug;
    /// A write as the store takes it.
    type Object: Clone + PartialEq;
    /// What the store sends back.
    type Answer: Clone;
    /// Writes `event` over everything held, at `at` ms on the page's clock, and names the write.
    ///
    /// # Errors
    /// The event has no write the store could take.
    fn seal(&mut self, event: &Self::Event, at: u64) -> Result<ObjectKey, String>;
    /// # Errors
    /// No write of that name is held.
    fn object(&self, key: &ObjectKey) -> Result<Self::Object, String>;
    /// Takes in what the store sent, and raises the frontier by its heads and by the heads of each value in it.
    ///
    /// # Errors
    /// The answer is not one this store can take.
    fn join(&mut self, answer: &Self::Answer) -> Result<(), String>;
    /// The person's own writes.
    ///
    /// # Errors
    /// What is held has no honest reading.
    fn own(&self) -> Result<Vec<Own<Self::Event>>, String>;
    /// The heads of everything the tab holds that the store has not refused.
    ///
    /// # Errors
    /// What is held has no honest reading.
    fn heads(&self) -> Result<BTreeMap<String, Vec<String>>, String>;
    /// The store of record's frontier, as the tab has heard it.
    fn frontier(&self) -> BTreeMap<String, Vec<String>>;
    /// The own writes in the history `heads` names.
    ///
    /// # Errors
    /// What is held has no honest reading.
    fn under(&self, heads: &BTreeMap<String, Vec<String>>) -> Result<BTreeSet<ObjectKey>, String>;
    /// Whether everything `old` names is in the history `new` names.
    ///
    /// # Errors
    /// What is held has no honest reading.
    fn descends(
        &self,
        new: &BTreeMap<String, Vec<String>>,
        old: &BTreeMap<String, Vec<String>>,
    ) -> Result<bool, String>;
}

/// One of the person's own writes: its name, when it was sealed on the page's clock, what it says, and whether the
/// store of record refused it.
#[derive(Debug, Clone, PartialEq)]
pub struct Own<E> {
    pub key: ObjectKey,
    pub at: u64,
    pub event: E,
    pub stands: Stands,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stands {
    Held,
    /// The store refused it, or a write it rests on, in these words.
    Refused {
        words: String,
    },
}

/// A store whose objects the tab can fold into `P`'s value.
pub trait Folds<P: Part<Event = Self::Event>>: Store {
    /// `f` over what the tab holds, at its own heads.
    ///
    /// # Errors
    /// What is held has no honest reading.
    fn fold(&self) -> Result<P::Value, String>;
}

/// A store whose answers carry values of `P` that the server computes.
pub trait Answers<P: Part<Event = Self::Event>>: Store {
    /// The answer to `reading` that `answer` holds, if it holds one.
    ///
    /// # Errors
    /// The answer holds a value for `reading` that is not one of `P`.
    fn answered(answer: &Self::Answer, reading: &str)
    -> Result<Option<Answered<P::Value>>, String>;
}

/// A value the server computed, and the heads it computed it at. Its only constructor takes both.
#[derive(Debug, Clone, PartialEq)]
pub struct Answered<V> {
    heads: BTreeMap<String, Vec<String>>,
    value: V,
}

impl<V> Answered<V> {
    pub fn new(heads: BTreeMap<String, Vec<String>>, value: V) -> Self {
        Self { heads, value }
    }

    #[must_use]
    pub fn heads(&self) -> &BTreeMap<String, Vec<String>> {
        &self.heads
    }

    #[must_use]
    pub fn value(&self) -> &V {
        &self.value
    }
}

/// How a store finds the answer to one reading in what the store of record sent.
type Answering<S, V> = fn(&<S as Store>::Answer, &str) -> Result<Option<Answered<V>>, String>;

/// Who computes a shared part's `f`, chosen once when the page starts.
pub enum Computes<S: Store, P: Part<Event = S::Event>> {
    /// The tab folds what it holds.
    Tab {
        fold: fn(&S) -> Result<P::Value, String>,
    },
    /// The server answers the reading of this name. The tab keeps the newest answer: `None` while none has come.
    Server {
        reading: &'static str,
        answered: Answering<S, P::Value>,
        newest: Option<Answered<P::Value>>,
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

/// What a part reads: the value at `at`, with the person's own writes `at` does not cover applied, and the own
/// writes the store of record's frontier does not cover.
pub struct Reading<P: Part> {
    pub value: P::Value,
    /// The heads the value stands at; `None` while no answer has come.
    pub at: Option<BTreeMap<String, Vec<String>>>,
    /// The own writes the frontier does not cover: the row each is about, and when it was sealed on the page's clock.
    pub own: BTreeMap<ObjectKey, (P::Key, u64)>,
    /// Those of them the store refused, or that rest on one it refused, in its words.
    pub refused: BTreeMap<ObjectKey, String>,
}

/// The person's own writes, oldest first, and those of them the store of record's frontier covers.
pub struct Writes<E> {
    own: Vec<Own<E>>,
    settled: BTreeSet<ObjectKey>,
}

impl<E> Writes<E> {
    /// # Errors
    /// What the store holds has no honest reading.
    pub fn of<S: Store<Event = E>>(store: &S) -> Result<Self, String> {
        let mut own = store.own()?;
        own.sort_by_key(|own| own.at);
        Ok(Self {
            own,
            settled: store.under(&store.frontier())?,
        })
    }

    /// The writes the store has neither taken nor refused, oldest first.
    pub(crate) fn unanswered(&self) -> impl Iterator<Item = &ObjectKey> {
        self.own
            .iter()
            .filter(|own| own.stands == Stands::Held && !self.settled.contains(&own.key))
            .map(|own| &own.key)
    }

    /// The writes to send: those the store has not answered, as objects.
    ///
    /// # Errors
    /// The store does not hold one of them.
    pub fn outbox<S: Store<Event = E>>(&self, store: &S) -> Result<Vec<S::Object>, String> {
        self.unanswered().map(|key| store.object(key)).collect()
    }

    /// Whether the writes named `keys` stand: the store refused none of them, and no later write satisfies `over`.
    pub(crate) fn stand(&self, keys: &[ObjectKey], over: impl Fn(&E) -> bool) -> bool {
        self.own
            .iter()
            .skip_while(|own| !keys.contains(&own.key))
            .all(|own| {
                if keys.contains(&own.key) {
                    own.stands == Stands::Held
                } else {
                    !over(&own.event)
                }
            })
    }
}

impl<S: Store, P: Part<Event = S::Event>> Computes<S, P> {
    /// Read by the tab, at once: never loading.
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
            newest: None,
        }
    }

    /// The part's reading over what the store holds.
    ///
    /// # Errors
    /// What the store holds has no honest reading.
    pub fn read(&self, store: &S, writes: &Writes<S::Event>) -> Result<Reading<P>, String> {
        let (value, at) = match self {
            // The tab's own heads descend from every own write, so nothing is left to apply.
            Self::Tab { fold } => (fold(store)?, Some(store.heads()?)),
            Self::Server { newest: None, .. } => (
                over::<P>(P::Value::default(), &writes.own, &BTreeSet::new()),
                None,
            ),
            Self::Server {
                newest: Some(answer),
                ..
            } => (
                over::<P>(
                    answer.value.clone(),
                    &writes.own,
                    &store.under(&answer.heads)?,
                ),
                Some(answer.heads.clone()),
            ),
        };
        let (own, refused) = writes.own.iter().fold(
            (BTreeMap::new(), BTreeMap::new()),
            |(mut own, mut refused), write| {
                let row = P::key(&write.event);
                if writes.settled.contains(&write.key) {
                    // The person tried again and the store took it, so what it refused before no longer speaks.
                    own.retain(|key, (of, _)| *of != row || !refused.contains_key(key));
                    return (own, refused);
                }
                own.insert(write.key.clone(), (row, write.at));
                if let Stands::Refused { words } = &write.stands {
                    refused.insert(write.key.clone(), words.clone());
                }
                (own, refused)
            },
        );
        Ok(Reading {
            value,
            at,
            own,
            refused,
        })
    }

    /// Keeps the answer `answer` holds for this part when its heads strictly descend from those of the answer kept.
    ///
    /// # Errors
    /// The answer holds a value for this part that is not one.
    pub fn heard(&mut self, store: &S, answer: &S::Answer) -> Result<(), String> {
        let Self::Server {
            reading,
            answered,
            newest,
        } = self
        else {
            return Ok(());
        };
        let Some(new) = answered(answer, reading)? else {
            return Ok(());
        };
        let newer = match newest {
            None => true,
            Some(old) => newer(store, &new.heads, &old.heads)?,
        };
        if newer {
            *newest = Some(new);
        }
        Ok(())
    }

    /// The name of the reading to ask the server for: while no answer has come, or while the frontier is newer than
    /// the answer kept.
    ///
    /// # Errors
    /// What the store holds has no honest reading.
    pub fn asks(&self, store: &S) -> Result<Option<&'static str>, String> {
        Ok(match self {
            Self::Tab { .. } => None,
            Self::Server {
                reading,
                newest: None,
                ..
            } => Some(*reading),
            Self::Server {
                reading,
                newest: Some(answer),
                ..
            } => newer(store, &store.frontier(), &answer.heads)?.then_some(*reading),
        })
    }
}

/// Whether `new` strictly descends from `old`.
fn newer<S: Store>(
    store: &S,
    new: &BTreeMap<String, Vec<String>>,
    old: &BTreeMap<String, Vec<String>>,
) -> Result<bool, String> {
    Ok(store.descends(new, old)? && !store.descends(old, new)?)
}

/// `value` with `apply` of each own write that is neither refused nor in `under`, oldest first.
fn over<P: Part>(
    mut value: P::Value,
    own: &[Own<P::Event>],
    under: &BTreeSet<ObjectKey>,
) -> P::Value {
    for write in own {
        if write.stands == Stands::Held && !under.contains(&write.key) {
            P::apply(&mut value, &write.event);
        }
    }
    value
}

impl<P: Part> Reading<P> {
    /// What the page reads: the value at its heads, and the gap of each own write the frontier does not cover.
    #[must_use]
    pub fn known(self, reach: Reach) -> KnownPart<P> {
        let Self {
            value,
            at,
            own,
            refused,
        } = self;
        let gap = own
            .into_iter()
            .map(|(key, (row, at))| {
                let gap = match (refused.get(&key), reach) {
                    (Some(words), _) => Gap::Refused {
                        words: words.clone(),
                    },
                    (None, Reach::Online) => Gap::Going,
                    (None, Reach::Offline) => Gap::KeptHere,
                };
                (key, Unsettled { row, at, gap })
            })
            .collect();
        KnownPart { value, at, gap }
    }
}
