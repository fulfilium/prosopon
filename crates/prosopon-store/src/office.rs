//! A store of record that a page hosts, with no server behind it.
//!
//! It is a set of objects, and taking is union. Which objects are refused is not stored: it is the judgment of each
//! event in the set, so the answer does not depend on the order or the batches the objects came in.

use std::collections::BTreeMap;

use prodrome_wasm_exports::Replica;
use serde::{Deserialize, Serialize};
use viewtree::replica::Store as _;

use crate::shelf::{Folded, Object, Recorded, Shelf, Stored, Value, Valued, genesis};

type Reading<R> = fn(&Replica<<R as Recorded>::Kind>) -> Result<serde_json::Value, String>;

/// What a page sends: its writes, and the readings it asks for.
#[derive(Deserialize)]
pub struct Sent {
    pub objects: Vec<Object>,
    readings: Vec<String>,
}

impl Sent {
    /// # Errors
    /// The body is not a send.
    pub fn read(body: &str) -> Result<Self, String> {
        serde_json::from_str(body).map_err(|error| error.to_string())
    }
}

/// A store of record a page hosts: a set of objects, a refusal and readings.
///
/// ```
/// # use prodrome::composed::{self, Composed};
/// # use prodrome::definitions::Definitions as D;
/// # use prodrome::event::{TodoEvent, canonical, mk_created};
/// # use prodrome::literal::Datetime;
/// # use prodrome::reference::Todo;
/// # use prodrome::schema::{Schema, both::Both, side::Side};
/// # use prosopon_store::{office::Office, shelf::Recorded};
/// # use viewtree::state::{Part, Writers};
/// # struct Titles;
/// # impl Part for Titles {
/// #     type Value = Vec<String>;
/// #     type Event = String;
/// #     type Key = String;
/// #     const WRITERS: Writers = Writers::Commute;
/// #     fn apply(value: &mut Vec<String>, title: &String) { value.push(title.clone()) }
/// #     fn key(title: &String) -> String { title.clone() }
/// # }
/// impl Recorded for Titles {
///     type Kind = Composed<Todo>;
///     fn vocabulary() -> Result<<Self::Kind as Schema>::Vocabulary, String> {
///         composed::vocabulary::<Todo>().map_err(|e| e.to_string())
///     }
///     fn print(title: &String, at: Datetime, by: &str) -> Result<String, String> {
///         let made = mk_created::<Todo>(title, at, by, title, "").map_err(|e| e.to_string())?;
///         Ok(canonical(&Both::<_, D>::of(Side::Left(made))))
///     }
///     fn event(recorded: &Self::Kind) -> Option<String> {
///         match recorded.side() {
///             Side::Left(TodoEvent::Created(made)) => Some(made.text.clone()),
///             Side::Left(_) | Side::Right(_) => None,
///         }
///     }
/// }
/// let mut office = Office::<Titles>::open("shop", "ada", 0, ["milk".to_owned()])?;
/// let answer = office.send(r#"{"objects":[],"readings":[]}"#)?;
/// # assert!(answer.contains("milk"));
/// # Ok::<(), String>(())
/// ```
pub struct Office<R: Recorded> {
    /// The objects taken, none of them marked refused.
    taken: Shelf<R>,
    judge: fn(&R::Kind) -> Option<String>,
    readings: BTreeMap<&'static str, Reading<R>>,
}

impl<R: Recorded> Office<R> {
    /// The store named `store`, with `first` as `actor`'s writes at `epoch` ms.
    /// It refuses nothing and computes no reading.
    ///
    /// # Errors
    /// The first objects have no honest print.
    pub fn open(
        store: &str,
        actor: &str,
        epoch: u64,
        first: impl IntoIterator<Item = R::Event>,
    ) -> Result<Self, String> {
        let mut taken = Shelf::new(actor, epoch, &genesis::<R>(store)?)?;
        for event in first {
            taken.seal(&event, 0)?;
        }
        Ok(Self {
            taken,
            judge: |_| None,
            readings: BTreeMap::new(),
        })
    }

    /// Refuses each event `judge` words.
    #[must_use]
    pub fn judging(mut self, judge: fn(&R::Kind) -> Option<String>) -> Self {
        self.judge = judge;
        self
    }

    /// Answers `name` with `F`.
    #[must_use]
    pub fn reading<F: Folded<R, Value: Serialize>>(mut self, name: &'static str) -> Self {
        self.readings.insert(name, |replica| {
            serde_json::to_value(F::read(replica)?).map_err(|error| error.to_string())
        });
        self
    }

    /// Takes objects.
    /// A refusal they claim is dropped: only this store's judgment refuses.
    ///
    /// # Errors
    /// The objects held and sent have no honest reading.
    pub fn receive(&mut self, objects: Vec<Object>) -> Result<(), String> {
        self.taken.join(&Stored {
            objects: objects
                .into_iter()
                .map(|object| Object {
                    refused: None,
                    ..object
                })
                .collect(),
            heads: Vec::new(),
            values: BTreeMap::new(),
        })
    }

    /// Answers a send of which it takes nothing: each object it sent is refused in `words`.
    ///
    /// # Errors
    /// The body is not a send, or what is held has no honest reading.
    pub fn refuse(&self, body: &str, words: &str) -> Result<String, String> {
        let sent = Sent::read(body)?;
        let mut answer = self.frame(&sent.readings)?;
        answer
            .objects
            .extend(sent.objects.into_iter().map(|object| Object {
                refused: Some(words.to_owned()),
                ..object
            }));
        serde_json::to_string(&answer).map_err(|error| error.to_string())
    }

    /// The objects taken, each refused one marked with the words.
    fn judged(&self) -> Result<Shelf<R>, String> {
        let mut judged = self.taken.clone();
        for node in Shelf::<R>::replica(&self.taken.held)?.read()?.nodes {
            if let Some(words) = node.event().and_then(self.judge)
                && let Some(object) = judged.held.get_mut(&node.name().to_hex())
            {
                object.refused = Some(words);
            }
        }
        Ok(judged)
    }

    /// `F` of what was not refused.
    ///
    /// # Errors
    /// What is held has no honest reading.
    pub fn read<F: Folded<R>>(&self) -> Result<F::Value, String> {
        F::read(&Shelf::<R>::replica(&self.judged()?.held)?)
    }

    /// All it holds, its heads and readings.
    ///
    /// The heads are those of what was not refused. A reading this store does not compute has no value.
    ///
    /// # Errors
    /// What is held has no honest reading.
    pub fn frame(&self, readings: &[String]) -> Result<Stored, String> {
        let judged = self.judged()?;
        let heads: Vec<String> = judged.heads()?.into_values().flatten().collect();
        let replica = Shelf::<R>::replica(&judged.held)?;
        let values = readings
            .iter()
            .filter_map(|name| self.readings.get_key_value(name.as_str()))
            .map(|(name, read)| {
                let valued = Valued {
                    heads: heads.clone(),
                    value: Value(read(&replica)?),
                };
                Ok(((*name).to_owned(), valued))
            })
            .collect::<Result<_, String>>()?;
        Ok(Stored {
            objects: judged.held.into_values().collect(),
            heads,
            values,
        })
    }

    /// Takes `{objects, readings}`; answers in JSON.
    ///
    /// # Errors
    /// The body is not a send, or its objects have no honest reading.
    pub fn send(&mut self, body: &str) -> Result<String, String> {
        let sent = Sent::read(body)?;
        self.receive(sent.objects)?;
        serde_json::to_string(&self.frame(&sent.readings)?).map_err(|error| error.to_string())
    }
}
