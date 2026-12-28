//! A server that judges what is written, as the end that a [`Shelf`](crate::shelf::Shelf) believes.
//!
//! Every letter between a page and its store is a [`Report::Begin`]. A page asks, and its store answers that one request.
//! The page joins what each run of its store reported. The store keeps nothing about a page, so it reads each letter
//! alone and has no exchange in which it could write a [`Report::Answer`].

use std::collections::{BTreeMap, BTreeSet};

use prodrome::dag::Dag;
use prodrome::event::{Envelope, Hash, canonical_envelope, seal_hash};
use prodrome::exchange::{Letter, Peer, Place, Report};
use prodrome::genesis::mk_genesis;
use prodrome::schema::Schema;
use prodrome_json::FromJson;
use prodrome_json::{At as Json, Refused};
use prosopon::kept::{Device, Given, Line};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use viewtree::replica::{Answers, Computed, Joined, Store as _};
use viewtree::state::{Holder, Part};

use crate::objects::Objects;
use crate::proof::{Proves, Writer};
use crate::shelf::{Believes, Had, Heard, Recorded, Shelf, Told, named};
use crate::tells::names;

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
    /// Of the things whose objects the letter brings: the last objects that the holder had when it answered before.
    #[serde(default)]
    pub before: BTreeSet<String>,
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

/// The object that begins the store named `store`.
pub(crate) fn first_of<R: Recorded>(store: &str) -> Result<Envelope<R::Kind>, String> {
    let genesis = mk_genesis(store, &"0".repeat(32)).map_err(|e| e.to_string())?;
    Ok(Envelope::Genesis(genesis))
}

/// `refused` with its names read.
pub(crate) fn named_words(
    refused: &BTreeMap<String, String>,
) -> Result<BTreeMap<Hash, String>, String> {
    let read = refused.iter().map(|(name, words)| {
        let name = Hash::new(name.as_str()).map_err(|e| e.to_string())?;
        Ok((name, words.clone()))
    });
    read.collect()
}

/// The store named `store` before any write, in `R`'s schema: every history of the part is written over it.
///
/// # Errors
/// The name has no honest genesis.
pub fn genesis<R: Recorded>(store: &str) -> Result<Stored, String> {
    let genesis = first_of::<R>(store)?;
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
        before: BTreeSet::new(),
    })
}

/// The server, as a page knows it.
#[derive(Clone)]
pub struct Server {
    told: Told,
    /// The letter to the server for the objects as they are. To write it reads all of them.
    says: Posted,
}

impl Server {
    pub(crate) fn told(&self) -> &Told {
        &self.told
    }

    fn new<E: Schema, P: Proves>(objects: &Objects<E, P>) -> Result<Self, String> {
        let told = Told::new(Peer::new(objects.writer().run.name(), []));
        let says = Self::letter(&told.peer, objects)?;
        Ok(Self { told, says })
    }

    /// The letter to the store of record, made on a copy: a letter that is only computed changes nothing.
    fn letter<E: Schema, P: Proves>(
        peer: &Peer,
        objects: &Objects<E, P>,
    ) -> Result<Posted, String> {
        let mine = objects.offered();
        let mine = mine.as_ref();
        let mut peer = peer.clone();
        peer.begin(mine, |name| Dag::print(mine, name), usize::MAX)
            .map(Posted)
            .map_err(|e| e.to_string())
    }

    fn over<E: Schema, P: Proves>(
        &mut self,
        objects: &mut Objects<E, P>,
        change: impl FnOnce(&mut Self, &mut Objects<E, P>),
    ) -> Result<(), String> {
        change(self, objects);
        if Self::letter(&self.told.peer, objects)? != self.says {
            self.told.peer.pass();
            self.says = Self::letter(&self.told.peer, objects)?;
        }
        Ok(())
    }

    fn as_holder(&self) -> impl Iterator<Item = (String, &Told)> {
        [(SERVER.to_owned(), &self.told)].into_iter()
    }

    fn named(&mut self, name: &str) -> Option<&mut Told> {
        (name == SERVER).then_some(&mut self.told)
    }

    /// The server speaks only to answer a letter.
    fn hear<E: Schema, P: Proves>(
        &mut self,
        objects: &mut Objects<E, P>,
        answer: &Stored,
    ) -> Result<Joined, String> {
        let Posted(Letter { report, prints }) = &answer.letter;
        let refused = named_words(&answer.refused)?;
        let before = self.told.peer.clone();
        objects.take(prints.iter().map(String::as_str), refused);
        self.told.peer.hear(report.clone());
        // A letter has a later place where it says something else.
        if Self::letter(&self.told.peer, objects)? != self.says {
            self.told.peer = before;
            self.told.peer.pass();
            self.told.peer.hear(report.clone());
            self.says = Self::letter(&self.told.peer, objects)?;
        }
        let names = || names(report).copied();
        if self.told.had() < Had::Whole && names().any(|name| name != *objects.genesis()) {
            let held = objects.held();
            let mut reached = held.closure(names()).into_iter();
            self.told
                .holds(if reached.all(|name| held.get(&name).is_some()) {
                    Had::Whole
                } else {
                    Had::Part
                });
        }
        Ok(Joined::Took)
    }
}

/// What a page gives a holder.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Gives {
    /// The device is to keep these, or to sign them.
    Device(Vec<Given>),
    Server(Posted),
}

/// What a holder says.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Says {
    Device(Line),
    Server(Stored),
}

impl FromJson for Says {
    fn read(at: Json<'_>) -> Result<Self, Refused> {
        at.read::<Stored>()
            .map(Self::Server)
            .or_else(|_| at.read().map(Self::Device))
    }
}

/// The device keeps every object, and what the server said of them. A page that nobody signs for has its device as a holder
/// too, so what the device keeps is one person's: the host opens another store for another person.
impl<P: Proves> Believes<P> for Server {
    type Letter = Gives;
    type Answer = Says;
    type Theirs = Stored;

    fn holders(&self) -> impl Iterator<Item = (String, &Told)> {
        self.as_holder()
    }

    fn holder(&mut self, name: &str) -> Option<&mut Told> {
        self.named(name)
    }

    fn letters<E: Schema>(
        &self,
        _: &Objects<E, P>,
        device: impl FnOnce() -> Vec<Given>,
    ) -> Result<BTreeMap<Holder, Gives>, String> {
        Ok([
            (Holder::Device, Gives::Device(device())),
            (server(), Gives::Server(self.says.clone())),
        ]
        .into())
    }

    fn gives(letter: &Gives) -> bool {
        match letter {
            Gives::Device(given) => !given.is_empty(),
            Gives::Server(Posted(letter)) => !letter.prints.is_empty(),
        }
    }

    fn heard<'a>(_: &Holder, answer: &'a Says) -> Heard<'a, Stored> {
        match answer {
            Says::Device(line) => Heard::Device(line),
            Says::Server(stored) => Heard::Other(stored),
        }
    }

    fn change<E: Schema>(
        &mut self,
        objects: &mut Objects<E, P>,
        change: impl FnOnce(&mut Self, &mut Objects<E, P>),
    ) -> Result<(), String> {
        self.over(objects, change)
    }

    fn join<E: Schema>(
        &mut self,
        objects: &mut Objects<E, P>,
        _: &Holder,
        answer: &Stored,
    ) -> Result<Joined, String> {
        self.hear(objects, answer)
    }
}

impl<R: Recorded, P: Proves> Shelf<R, P, Server> {
    /// The store that `opening`, an answer of the server or [`genesis`], begins, with what `device` kept of it. The writes
    /// are `writer`'s. A history that began again is another store, so what the device kept of the older one stays there.
    ///
    /// # Errors
    /// The opening does not have one genesis, or has an object with no honest reading.
    pub fn open(
        vocabulary: &<R::Kind as Schema>::Vocabulary,
        writer: Writer<P::Key>,
        opening: &Stored,
        device: &Device,
    ) -> Result<Self, String> {
        let prints = opening.letter.0.prints.iter().map(String::as_str);
        let begun = Dag::<R::Kind>::from_texts(vocabulary, prints).geneses();
        let mut begun = begun.into_iter();
        let (Some(genesis), None) = (begun.next(), begun.next()) else {
            return Err("the opening of a store has one genesis".to_owned());
        };
        let objects = Objects::new(vocabulary.clone(), writer, genesis);
        let end = Server::new(&objects)?;
        let mut shelf = Self::of(objects, end);
        shelf.hear(&server(), opening)?;
        let things = device.things().to_vec();
        shelf.join(&Holder::Device, &Says::Device(Line::Opened { things }))?;
        Ok(shelf)
    }
}

impl<R: Recorded, P: Proves, F: Part<Event = R::Event, Value: DeserializeOwned>> Answers<F>
    for Shelf<R, P, Server>
{
    /// The device computes no value.
    fn answered(answer: &Says, reading: &str) -> Result<Option<Computed<F::Value>>, String> {
        let Says::Server(answer) = answer else {
            return Ok(None);
        };
        let (Report::Begin { both, more, .. } | Report::Answer { both, more, .. }) =
            &answer.letter.0.report;
        let value = answer
            .values
            .get(reading)
            .map(|value| {
                serde_json::from_value(value.0.clone()).map_err(|e| format!("{reading}: {e}"))
            })
            .transpose()?;
        let before = answer.before.iter().map(|name| Hash::new(name.as_str()));
        let before = before
            .collect::<Result<BTreeSet<_>, _>>()
            .map_err(|e| e.to_string())?;
        Ok(Some(Computed {
            heads: named(both | more),
            before: named(before),
            value,
        }))
    }
}
