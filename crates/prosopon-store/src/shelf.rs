//! A Prodrome store as a page's tab holds it: every text the device holds, the words of the ones the store of record
//! refused, and what the store of record has said that it holds.
//!
//! Two shelves that have heard the same texts hold the same, in any order of arrival: a text is named by its bytes, and
//! taking is union. A write is held at once, and it is settled once a report of the store of record is over it.
//!
//! Every letter between a page and its store is a [`Report::Begin`]: neither keeps an exchange, so each letter is read
//! alone, and replaces what the reader heard before. A page asks, and its store answers that one request. A
//! [`Report::Answer`] is for a side that kept the exchange it answers, so neither writes one.

use std::collections::{BTreeMap, BTreeSet};
use std::marker::PhantomData;

use chrono::DateTime;
use prodrome::dag::Dag;
use prodrome::event::{Envelope, Hash, canonical_envelope, parents_of, seal_hash};
use prodrome::exchange::{Letter, Peer, Place, Report};
use prodrome::genesis::mk_genesis;
use prodrome::literal::Datetime;
use prodrome::schema::Schema;
use prodrome_json::FromJson;
use prodrome_json::{At as Json, Refused};
use prodrome_wasm_exports::{Opening, Replica, append};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::json;
use viewtree::replica::{Answers, Folds, Heads, Joined, Own, Store};
use viewtree::state::{Holder, Kept, ObjectKey, Part, Said, Standing};

use crate::covers::refusals;
use crate::run::Run;

/// A shared part whose events are written in a Prodrome schema.
pub trait Recorded: Part {
    type Kind: Schema;
    /// The print of `event`, made by `actor` at `at`.
    ///
    /// # Errors
    /// The event has no honest print.
    fn print(event: &Self::Event, at: Datetime, actor: &str) -> Result<String, String>;
    /// The event that `recorded` is the print of: `event(print(e))` is `e`. It is `None` for a record of the schema
    /// that no event of this part prints.
    fn event(recorded: &Self::Kind) -> Option<Self::Event>;
}

/// A part the tab computes from a store of `R`'s schema: `f` over the replica.
pub trait Folded<R: Recorded>: Part<Event = R::Event> {
    /// # Errors
    /// The replica's objects have no honest reading.
    fn read(replica: &Replica<R::Kind>) -> Result<Self::Value, String>;
}

/// The holder that judges what the shelf writes.
pub const SERVER: &str = "server";

/// The store of record, as a holder.
#[must_use]
pub fn server() -> Holder {
    Holder::Other(SERVER.to_owned())
}

/// A letter as it travels. It is a print, in a JSON string.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Posted(pub Letter);

impl Serialize for Posted {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_str(&self.0.print())
    }
}

impl<'de> Deserialize<'de> for Posted {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        Letter::parse(&String::deserialize(from)?)
            .map(Self)
            .map_err(serde::de::Error::custom)
    }
}

impl FromJson for Posted {
    fn read(at: Json<'_>) -> Result<Self, Refused> {
        Letter::parse(&at.read::<String>()?)
            .map(Self)
            .map_err(|e| Refused::message(&e))
    }
}

/// What the store of record sends. These are its letter, its words for each write it was offered and refused, by the
/// write's name, and the value of each reading it was asked for, at the history the letter reports.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, FromJson)]
pub struct Stored {
    pub letter: Posted,
    #[serde(default)]
    pub refused: BTreeMap<String, String>,
    #[serde(default)]
    pub values: BTreeMap<String, Value>,
}

/// A JSON value, read whole. Which part's value it is, only the part that asked for it knows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Value(pub serde_json::Value);

impl FromJson for Value {
    fn read(at: Json<'_>) -> Result<Self, Refused> {
        use prodrome_json::Number;
        use serde_json::Value as V;
        let Some(at) = at.present() else {
            return Ok(Self(V::Null));
        };
        let value = if let Ok(b) = at.boolean() {
            V::Bool(b)
        } else if let Ok(number) = at.number() {
            match number {
                Number::Unsigned(n) => V::from(n),
                Number::Negative(n) => V::from(n),
                Number::Float(x) => V::from(x),
            }
        } else if let Ok(text) = at.str() {
            V::String(text.to_owned())
        } else if let Ok(items) = at.array() {
            V::Array(
                items
                    .items()
                    .map(|item| item.read::<Self>().map(|v| v.0))
                    .collect::<Result<_, _>>()?,
            )
        } else {
            V::Object(
                at.object()?
                    .members()
                    .map(|(name, item)| Ok((name.str()?.to_owned(), item.read::<Self>()?.0)))
                    .collect::<Result<_, Refused>>()?,
            )
        };
        Ok(Self(value))
    }
}

/// Texts under the names their bytes give them, the refusals among them, and what they read as. [`Texts::of`] alone
/// makes one, so the replicas are always those of the texts and the refusals beside them.
#[derive(Clone)]
struct Texts<K: Schema> {
    held: BTreeMap<Hash, String>,
    /// The greatest of the words that the store of record refused each text in: the order of its answers does not matter.
    refused: BTreeMap<Hash, String>,
    /// Every text held, refused ones too.
    all: Replica<K>,
    /// What the store of record did not refuse.
    history: Replica<K>,
}

impl<K: Schema> Texts<K> {
    /// # Errors
    /// The texts have no honest reading.
    fn of(
        schema: &K::Vocabulary,
        held: BTreeMap<Hash, String>,
        refused: BTreeMap<Hash, String>,
    ) -> Result<Self, String> {
        let all = replica(schema, &held, &BTreeMap::new())?;
        let history = if refused.is_empty() {
            all.clone()
        } else {
            replica(schema, &held, &refused)?
        };
        Ok(Self {
            held,
            refused,
            all,
            history,
        })
    }

    /// Adds texts, and words of refusal. On an error nothing is added.
    ///
    /// # Errors
    /// The texts have no honest reading.
    fn take(
        &mut self,
        prints: impl IntoIterator<Item = String>,
        words: BTreeMap<Hash, String>,
    ) -> Result<(), String> {
        let (mut held, mut refused) = (self.held.clone(), self.refused.clone());
        held.extend(
            prints
                .into_iter()
                .map(|print| (Hash::of_bytes(print.as_bytes()), print)),
        );
        for (name, words) in words {
            let held = refused.entry(name).or_default();
            *held = words.max(std::mem::take(held));
        }
        if (held.len(), &refused) != (self.held.len(), &self.refused) {
            *self = Self::of(self.all.schema(), held, refused)?;
        }
        Ok(())
    }
}

/// The replica of `held`, without the texts that `refused` names and what rests on them.
///
/// # Errors
/// The texts have no honest reading.
fn replica<K: Schema>(
    schema: &K::Vocabulary,
    held: &BTreeMap<Hash, String>,
    refused: &BTreeMap<Hash, String>,
) -> Result<Replica<K>, String> {
    let rows: Vec<serde_json::Value> = held
        .iter()
        .map(|(name, text)| json!({ "hash": name.to_hex(), "text": text, "refused": refused.get(name) }))
        .collect();
    let replica = Replica::at(schema.clone(), Opening::keeper(&json!(rows).to_string())?);
    replica.read()?;
    Ok(replica)
}

/// A store in a tab. It is the texts it holds, and what its store of record has reported.
pub struct Shelf<R: Recorded> {
    /// Whose writes these are.
    actor: String,
    /// The wall clock, in ms since 1970, when the page's clock read zero.
    epoch: u64,
    texts: Texts<R::Kind>,
    server: Peer,
    part: PhantomData<fn() -> R>,
}

impl<R: Recorded> Clone for Shelf<R> {
    fn clone(&self) -> Self {
        Self {
            actor: self.actor.clone(),
            epoch: self.epoch,
            texts: self.texts.clone(),
            server: self.server.clone(),
            part: PhantomData,
        }
    }
}

/// The store named `store` before any write, in `R`'s schema: every history of the part is written over it.
///
/// # Errors
/// The name has no honest genesis.
pub fn genesis<R: Recorded>(store: &str) -> Result<Stored, String> {
    let genesis: Envelope<R::Kind> =
        Envelope::Genesis(mk_genesis(store, &"0".repeat(32)).map_err(|e| e.to_string())?);
    Ok(Stored {
        letter: Posted(Letter {
            report: Report::Begin {
                place: Place {
                    run: seal_hash(&genesis),
                    at: 0,
                },
                heard: BTreeMap::new(),
                both: BTreeSet::new(),
                more: BTreeSet::from([seal_hash(&genesis)]),
            },
            prints: vec![canonical_envelope(&genesis)],
        }),
        refused: BTreeMap::new(),
        values: BTreeMap::new(),
    })
}

/// The instant `ms` after 1970. It is stamped data, and orders nothing.
pub(crate) fn instant(ms: u64) -> Result<Datetime, String> {
    let ms = i64::try_from(ms).map_err(|e| e.to_string())?;
    let when = DateTime::from_timestamp_millis(ms)
        .ok_or("the clock is past the calendar")?
        .naive_utc();
    prodrome::fpl::datetime_of(when).map_err(|e| e.to_string())
}

impl<R: Recorded> Shelf<R> {
    /// The shelf of this `run` of the program, which has heard `opening`. Its writes are `actor`'s, and the page's
    /// clock read zero at `epoch` ms since 1970.
    ///
    /// # Errors
    /// The texts have no honest reading.
    pub fn new(
        vocabulary: &<R::Kind as Schema>::Vocabulary,
        run: Run,
        actor: &str,
        epoch: u64,
        opening: &Stored,
    ) -> Result<Self, String> {
        let mut shelf = Self {
            actor: actor.to_owned(),
            epoch,
            texts: Texts::of(vocabulary, BTreeMap::new(), BTreeMap::new())?,
            server: Peer::new(run.name(), []),
            part: PhantomData,
        };
        shelf.join(&server(), opening)?;
        Ok(shelf)
    }

    /// The replica of every text held, refused ones too.
    pub(crate) fn all(&self) -> &Replica<R::Kind> {
        &self.texts.all
    }

    /// The replica of the texts held, without those that `refused` names and what rests on them.
    ///
    /// # Errors
    /// The texts have no honest reading.
    pub(crate) fn without(
        &self,
        refused: &BTreeMap<Hash, String>,
    ) -> Result<Replica<R::Kind>, String> {
        replica(self.texts.all.schema(), &self.texts.held, refused)
    }

    /// Takes texts in, each under the name its bytes give it. On an error it takes none.
    ///
    /// # Errors
    /// The texts have no honest reading.
    pub(crate) fn take(&mut self, prints: impl IntoIterator<Item = String>) -> Result<(), String> {
        self.texts.take(prints, BTreeMap::new())
    }

    /// The letter to the store of record, made on a copy: `begin` marks the exchange, which neither side keeps.
    fn letter(&self) -> Result<Letter, String> {
        let mine = self.texts.history.read()?.dag;
        let mut peer = self.server.clone();
        peer.begin(mine, |name| Dag::print(mine, name), usize::MAX)
            .map_err(|e| e.to_string())
    }

    pub(crate) fn holds(&self, name: &Hash) -> bool {
        self.texts.held.contains_key(name)
    }

    /// The person's writes among the texts held, refused ones too: every event of `actor`. It is read from the texts,
    /// so a write is still theirs after a reload.
    fn written(&self) -> Result<Vec<Written<'_, R::Kind>>, String> {
        let held = self.all().read()?.dag;
        made(held, |_, event| event.actor().as_str() == self.actor)
    }
}

/// A write of the person: its name, its instant in ms since 1970, and what it says.
pub(crate) struct Written<'a, E> {
    pub(crate) name: Hash,
    pub(crate) ms: u64,
    pub(crate) event: &'a E,
}

/// The writes in `held` that are the person's own, in the order they were made in. Each comes after the writes it was
/// made over, and two that neither was made over come in the order of their instants: a second try does not rest on the
/// write that was refused, and a phone and a laptop that were apart did not see each other's.
pub(crate) fn made<E: Schema>(
    held: &Dag<E>,
    own: impl Fn(&Hash, &E) -> bool,
) -> Result<Vec<Written<'_, E>>, String> {
    // The latest instant of a write of the person at or under each object.
    let mut latest: BTreeMap<Hash, u64> = BTreeMap::new();
    let mut written = Vec::new();
    for name in held.linearise().map_err(|e| e.to_string())? {
        let object = held.get(name);
        let parents = object.map(parents_of).unwrap_or_default();
        let under = parents.iter().filter_map(|name| latest.get(name));
        let under = under.max().copied().unwrap_or(0);
        let event = object.and_then(Envelope::event);
        let event = event.filter(|event| own(name, event));
        let ms = event.map_or(under, |event| under.max(milliseconds(event.at())));
        latest.insert(*name, ms);
        written.extend(event.map(|event| Written {
            name: *name,
            ms,
            event,
        }));
    }
    written.sort_by_key(|write| write.ms);
    Ok(written)
}

/// The instant of a write that is made at `ms`. A store names an event by what it says, so two taps that say the same
/// thing in the same instant would be one event: each is a millisecond after the last of `written`, at the least.
pub(crate) fn after<E>(written: &[Written<'_, E>], ms: u64) -> Result<Datetime, String> {
    instant(written.last().map_or(ms, |last| ms.max(last.ms + 1)))
}

/// The ms since 1970 at `at`, and zero for an instant before it.
pub(crate) fn milliseconds(at: Datetime) -> u64 {
    let ms = prodrome::fpl::instant_of(at).and_utc().timestamp_millis();
    u64::try_from(ms).unwrap_or(0)
}

/// The heads as a page names them: a shelf is one store.
pub(crate) fn named(names: impl IntoIterator<Item = Hash>) -> Heads {
    let names = names.into_iter().map(Hash::to_hex).collect();
    BTreeMap::from([("store".to_owned(), names)])
}

/// The names of `heads` that are hashes, which are all the shelf ever writes.
pub(crate) fn hashes(heads: &Heads) -> impl Iterator<Item = Hash> + '_ {
    heads
        .values()
        .flatten()
        .filter_map(|head| Hash::new(head.as_str()).ok())
}

impl<R: Recorded> Store for Shelf<R> {
    type Event = R::Event;
    type Letter = Posted;
    type Answer = Stored;

    fn seal(&mut self, event: &R::Event, at: u64) -> Result<ObjectKey, String> {
        let at = after(&self.written()?, self.epoch.saturating_add(at))?;
        let print = R::print(event, at, &self.actor)?;
        let mut replica = self.texts.history.clone();
        let answer: serde_json::Value = serde_json::from_str(&append(&mut replica, &print, None)?)
            .map_err(|e| e.to_string())?;
        self.server.pass();
        let hash = answer["hash"].as_str().ok_or("the store named no object")?;
        let objects = answer["objects"].as_array().into_iter().flatten();
        self.take(objects.filter_map(|object| Some(object["text"].as_str()?.to_owned())))?;
        Ok(ObjectKey(hash.to_owned()))
    }

    fn letters(&self) -> Result<BTreeMap<Holder, Posted>, String> {
        Ok(BTreeMap::from([(server(), Posted(self.letter()?))]))
    }

    fn gives(Posted(letter): &Posted) -> bool {
        !letter.prints.is_empty()
    }

    /// The server speaks only to answer a letter.
    fn join(&mut self, _: &Holder, answer: &Stored) -> Result<Joined, String> {
        let Posted(Letter { report, prints }) = &answer.letter;
        let refused = answer
            .refused
            .iter()
            .map(|(name, words)| {
                let name = Hash::new(name.as_str()).map_err(|e| e.to_string())?;
                Ok((name, words.clone()))
            })
            .collect::<Result<_, String>>()?;
        let before = self.server.clone();
        let said = self.letter()?;
        self.texts.take(prints.iter().cloned(), refused)?;
        self.server.hear(report.clone());
        // A letter has a later place where it says something else.
        if self.letter()? != said {
            self.server = before;
            self.server.pass();
            self.server.hear(report.clone());
        }
        Ok(Joined::Took)
    }

    fn own(&self) -> Result<Vec<Own<R::Event>>, String> {
        let refused = refusals(&self.texts.history)?;
        // A refusal takes a write out of the history, and not out of what the store has said.
        let reached = self
            .server
            .reached(self.all().read()?.dag)
            .map_err(|e| e.to_string())?;
        let said = |name: &Hash| match refused.get(name) {
            Some(words) => Said::Refused {
                words: words.clone(),
            },
            None if reached.contains(name) => Said::Has,
            None => Said::NotYet,
        };
        let own = |Written { name, ms, event }: Written<'_, R::Kind>| {
            Some(Own {
                key: ObjectKey(name.to_hex()),
                at: ms.saturating_sub(self.epoch),
                event: R::event(event)?,
                standing: Standing {
                    device: Kept::NotYet,
                    others: BTreeMap::from([(SERVER.to_owned(), said(&name))]),
                },
            })
        };
        Ok(self.written()?.into_iter().filter_map(own).collect())
    }

    fn heads(&self) -> Result<Heads, String> {
        Ok(named(self.texts.history.read()?.dag.tips()))
    }

    fn history(&self, heads: &Heads) -> Result<BTreeSet<ObjectKey>, String> {
        let history = self.texts.history.read()?.dag.closure(hashes(heads));
        Ok(history
            .iter()
            .map(|name| ObjectKey(name.to_hex()))
            .collect())
    }
}

impl<R: Recorded, P: Folded<R>> Folds<P> for Shelf<R> {
    fn fold(&self) -> Result<P::Value, String> {
        P::read(&self.texts.history)
    }
}

impl<R: Recorded, P: Part<Event = R::Event, Value: DeserializeOwned>> Answers<P> for Shelf<R> {
    fn answered(answer: &Stored, reading: &str) -> Result<(Heads, Option<P::Value>), String> {
        let (Report::Begin { both, more, .. } | Report::Answer { both, more, .. }) =
            &answer.letter.0.report;
        let value = answer
            .values
            .get(reading)
            .map(|value| {
                serde_json::from_value(value.0.clone()).map_err(|e| format!("{reading}: {e}"))
            })
            .transpose()?;
        Ok((named(both | more), value))
    }
}
