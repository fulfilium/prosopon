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
use prosopon::kept::{Given, Line};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use viewtree::replica::{Answers, Heads, Joined};
use viewtree::state::{Holder, Part};

use crate::objects::Objects;
use crate::proof::{Proves, Session, Signed, Writer};
use crate::shelf::{Believes, Heard, Recorded, Shelf, Told, named};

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
    })
}

/// The server, as a page knows it.
#[derive(Clone)]
pub struct Server(Told);

impl Server {
    /// The letter to the store of record, made on a copy: a letter that is only computed changes nothing.
    fn letter<E: Schema, P: Proves>(&self, objects: &Objects<E, P>) -> Result<Posted, String> {
        let mine = objects.offered();
        let mine = mine.as_ref();
        let mut peer = self.0.peer.clone();
        peer.begin(mine, |name| Dag::print(mine, name), usize::MAX)
            .map(Posted)
            .map_err(|e| e.to_string())
    }

    fn over<E: Schema, P: Proves>(
        &mut self,
        objects: &mut Objects<E, P>,
        change: impl FnOnce(&mut Self, &mut Objects<E, P>),
    ) -> Result<(), String> {
        let said = self.letter(objects)?;
        change(self, objects);
        if self.letter(objects)? != said {
            self.0.peer.pass();
        }
        Ok(())
    }

    fn as_holder(&self) -> impl Iterator<Item = (String, &Told)> {
        [(SERVER.to_owned(), &self.0)].into_iter()
    }

    fn named(&mut self, name: &str) -> Option<&mut Told> {
        (name == SERVER).then_some(&mut self.0)
    }

    /// The server speaks only to answer a letter.
    fn hear<E: Schema, P: Proves>(
        &mut self,
        objects: &mut Objects<E, P>,
        answer: &Stored,
    ) -> Result<Joined, String> {
        let Posted(Letter { report, prints }) = &answer.letter;
        let refused = named_words(&answer.refused)?;
        let before = self.0.peer.clone();
        let said = self.letter(objects)?;
        objects.take(prints.iter().map(String::as_str), refused);
        self.0.peer.hear(report.clone());
        // A letter has a later place where it says something else.
        if self.letter(objects)? != said {
            self.0.peer = before;
            self.0.peer.pass();
            self.0.peer.hear(report.clone());
        }
        Ok(Joined::Took)
    }
}

/// The browser keeps nothing: a write that no key proves would be sent by the next person who signs in.
impl Believes<Session> for Server {
    type Letter = Posted;
    type Answer = Stored;
    type Theirs = Stored;

    fn holders(&self) -> impl Iterator<Item = (String, &Told)> {
        self.as_holder()
    }

    fn holder(&mut self, name: &str) -> Option<&mut Told> {
        self.named(name)
    }

    fn letters<E: Schema>(
        &self,
        objects: &Objects<E, Session>,
        _: impl FnOnce() -> Vec<Given>,
    ) -> Result<BTreeMap<Holder, Posted>, String> {
        Ok([(server(), self.letter(objects)?)].into())
    }

    fn gives(Posted(letter): &Posted) -> bool {
        !letter.prints.is_empty()
    }

    fn heard<'a>(_: &Holder, answer: &'a Stored) -> Heard<'a, Stored> {
        Heard::Other(answer)
    }

    fn change<E: Schema>(
        &mut self,
        objects: &mut Objects<E, Session>,
        change: impl FnOnce(&mut Self, &mut Objects<E, Session>),
    ) -> Result<(), String> {
        self.over(objects, change)
    }

    fn join<E: Schema>(
        &mut self,
        objects: &mut Objects<E, Session>,
        _: &Holder,
        answer: &Stored,
    ) -> Result<Joined, String> {
        self.hear(objects, answer)
    }
}

/// What a page whose writes are signed gives a holder.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Gives {
    /// The device is to keep these, or to sign them.
    Device(Vec<Given>),
    Server(Posted),
}

/// What a holder of such a page says.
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

/// The browser keeps every object, and what the server said of them.
impl Believes<Signed> for Server {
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
        objects: &Objects<E, Signed>,
        device: impl FnOnce() -> Vec<Given>,
    ) -> Result<BTreeMap<Holder, Gives>, String> {
        Ok([
            (Holder::Device, Gives::Device(device())),
            (server(), Gives::Server(self.letter(objects)?)),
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
        objects: &mut Objects<E, Signed>,
        change: impl FnOnce(&mut Self, &mut Objects<E, Signed>),
    ) -> Result<(), String> {
        self.over(objects, change)
    }

    fn join<E: Schema>(
        &mut self,
        objects: &mut Objects<E, Signed>,
        _: &Holder,
        answer: &Stored,
    ) -> Result<Joined, String> {
        self.hear(objects, answer)
    }
}

impl<R: Recorded, P: Proves> Shelf<R, P, Server>
where
    Server: Believes<P, Theirs = Stored>,
{
    /// The store that `opening`, an answer of the server or [`genesis`], begins. The writes are `writer`'s.
    ///
    /// # Errors
    /// The opening does not have one genesis, or has an object with no honest reading.
    pub fn open(
        vocabulary: &<R::Kind as Schema>::Vocabulary,
        writer: Writer<P::Key>,
        opening: &Stored,
    ) -> Result<Self, String> {
        let prints = opening.letter.0.prints.iter().map(String::as_str);
        let begun = Dag::<R::Kind>::from_texts(vocabulary, prints).geneses();
        let mut begun = begun.into_iter();
        let (Some(genesis), None) = (begun.next(), begun.next()) else {
            return Err("the opening of a store has one genesis".to_owned());
        };
        let end = Server(Told::new(Peer::new(writer.run.name(), [])));
        let objects = Objects::new(vocabulary.clone(), writer, genesis);
        let mut shelf = Self::of(objects, end);
        shelf.hear(&server(), opening)?;
        Ok(shelf)
    }
}

/// Which history the server computed the value of `reading` over, and the value.
pub(crate) fn computed<V: DeserializeOwned>(
    answer: &Stored,
    reading: &str,
) -> Result<(Heads, Option<V>), String> {
    let (Report::Begin { both, more, .. } | Report::Answer { both, more, .. }) =
        &answer.letter.0.report;
    let value = answer
        .values
        .get(reading)
        .map(|value| serde_json::from_value(value.0.clone()).map_err(|e| format!("{reading}: {e}")))
        .transpose()?;
    Ok((named(both | more), value))
}

impl<R: Recorded, F: Part<Event = R::Event, Value: DeserializeOwned>> Answers<F>
    for Shelf<R, Session, Server>
{
    fn answered(answer: &Stored, reading: &str) -> Result<(Heads, Option<F::Value>), String> {
        computed(answer, reading)
    }
}
