//! A store kept as data, for the laws and the host boundary. The store of record is one chain of writes, so a set of
//! heads is the list of the writes it covers, and one set descends from another when it holds every write of it.
//! Each write marks a row.

#![allow(dead_code, reason = "each test uses part of the toy")]

use std::collections::{BTreeMap, BTreeSet};

use prodrome_json::FromJson;
use serde::Serialize;
use viewtree::replica::{Answered, Answers, Folds, Own, Stands, Store};
use viewtree::state::{ObjectKey, Part, Writers};

/// The name of the toy store in a set of heads.
pub const LOG: &str = "log";

/// The one reading the toy store of record computes.
pub const TALLY: &str = "tally";

/// Rows marked on: any two marks give the same rows in either order. The tab folds it.
pub struct Marks;

impl Part for Marks {
    type Value = BTreeSet<u8>;
    type Event = u8;
    type Key = u8;
    const WRITERS: Writers = Writers::Commute;
    fn apply(value: &mut BTreeSet<u8>, row: &u8) {
        value.insert(*row);
    }
    fn key(row: &u8) -> u8 {
        *row
    }
}

/// How many marks were made. The server computes it.
pub struct Tally;

impl Part for Tally {
    type Value = u64;
    type Event = u8;
    type Key = ();
    const WRITERS: Writers = Writers::Commute;
    fn apply(value: &mut u64, _: &u8) {
        *value += 1;
    }
    fn key(_: &u8) {}
}

/// A write as it travels.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, FromJson)]
pub struct Entry {
    pub key: String,
    pub row: u8,
}

/// The tally the store of record computed, at the writes it names.
#[derive(Debug, Clone, PartialEq, Eq, FromJson)]
pub struct Valued {
    pub heads: Vec<String>,
    pub value: u64,
}

/// What the store of record sends: its chain as it held it, the writes it refused in its words, and the readings
/// asked for.
#[derive(Debug, Clone, PartialEq, Eq, FromJson)]
pub struct Answer {
    pub log: Vec<Entry>,
    pub refused: BTreeMap<String, String>,
    pub values: BTreeMap<String, Valued>,
}

/// What the tab holds: its own writes in the order sealed, the longest chain heard, the refusals heard, and the
/// writes the store of record's frontier covers.
#[derive(Debug, Clone, Default)]
pub struct Held {
    own: Vec<(ObjectKey, u8, u64)>,
    log: Vec<Entry>,
    refused: BTreeMap<String, String>,
    frontier: BTreeSet<String>,
}

fn keys(heads: &BTreeMap<String, Vec<String>>) -> BTreeSet<String> {
    heads.get(LOG).into_iter().flatten().cloned().collect()
}

impl Store for Held {
    type Event = u8;
    type Object = Entry;
    type Answer = Answer;

    fn seal(&mut self, row: &u8, at: u64) -> Result<ObjectKey, String> {
        let key = ObjectKey(format!("w{:04}", self.own.len()));
        self.own.push((key.clone(), *row, at));
        Ok(key)
    }

    fn object(&self, key: &ObjectKey) -> Result<Entry, String> {
        self.own
            .iter()
            .find(|(k, ..)| k == key)
            .map(|(k, row, _)| Entry {
                key: k.0.clone(),
                row: *row,
            })
            .ok_or_else(|| format!("no write {}", key.0))
    }

    fn join(&mut self, answer: &Answer) -> Result<(), String> {
        if answer.log.len() > self.log.len() {
            self.log.clone_from(&answer.log);
        }
        self.refused.extend(answer.refused.clone());
        self.frontier
            .extend(answer.log.iter().map(|entry| entry.key.clone()));
        for valued in answer.values.values() {
            self.frontier.extend(valued.heads.iter().cloned());
        }
        Ok(())
    }

    fn own(&self) -> Result<Vec<Own<u8>>, String> {
        Ok(self
            .own
            .iter()
            .map(|(key, row, at)| Own {
                key: key.clone(),
                at: *at,
                event: *row,
                stands: match self.refused.get(&key.0) {
                    Some(words) => Stands::Refused {
                        words: words.clone(),
                    },
                    None => Stands::Held,
                },
            })
            .collect())
    }

    fn heads(&self) -> Result<BTreeMap<String, Vec<String>>, String> {
        let held = self.log.iter().map(|entry| entry.key.clone());
        let own = self
            .own
            .iter()
            .map(|(key, ..)| key.0.clone())
            .filter(|key| !self.refused.contains_key(key));
        Ok(BTreeMap::from([(
            LOG.to_owned(),
            held.chain(own).collect(),
        )]))
    }

    fn frontier(&self) -> BTreeMap<String, Vec<String>> {
        BTreeMap::from([(LOG.to_owned(), self.frontier.iter().cloned().collect())])
    }

    fn under(&self, heads: &BTreeMap<String, Vec<String>>) -> Result<BTreeSet<ObjectKey>, String> {
        let keys = keys(heads);
        Ok(self
            .own
            .iter()
            .map(|(key, ..)| key.clone())
            .filter(|key| keys.contains(&key.0))
            .collect())
    }

    fn descends(
        &self,
        new: &BTreeMap<String, Vec<String>>,
        old: &BTreeMap<String, Vec<String>>,
    ) -> Result<bool, String> {
        Ok(keys(old).is_subset(&keys(new)))
    }
}

impl Folds<Marks> for Held {
    fn fold(&self) -> Result<BTreeSet<u8>, String> {
        let held = self.log.iter().map(|entry| entry.row);
        let own = self
            .own
            .iter()
            .filter(|(key, ..)| !self.refused.contains_key(&key.0))
            .map(|(_, row, _)| *row);
        Ok(held.chain(own).collect())
    }
}

impl Answers<Tally> for Held {
    fn answered(answer: &Answer, reading: &str) -> Result<Option<Answered<u64>>, String> {
        Ok(answer.values.get(reading).map(|valued| {
            Answered::new(
                BTreeMap::from([(LOG.to_owned(), valued.heads.clone())]),
                valued.value,
            )
        }))
    }
}

/// The tally's `f` over what the tab holds: one for each write held that the store has not refused. It is the store
/// of record's tally when the tab holds its whole chain.
pub fn tally(held: &Held) -> Result<u64, String> {
    Ok(keys(&held.heads()?).len() as u64)
}

/// The store of record: one chain of the writes it took, and the words of each it refused. It refuses a mark on a
/// row at or past [`REFUSED_FROM`].
#[derive(Debug, Clone, Default)]
pub struct Record {
    pub log: Vec<Entry>,
    pub refused: BTreeMap<String, String>,
}

/// The store refuses a mark on a row at or past this one.
pub const REFUSED_FROM: u8 = 200;
pub const NO: &str = "No such row.";

impl Record {
    /// Takes what is sent, but a mark past the board.
    pub fn take(&mut self, objects: &[Entry]) {
        for entry in objects {
            if entry.row >= REFUSED_FROM {
                self.refused.insert(entry.key.clone(), NO.to_owned());
            } else if !self.log.contains(entry) {
                self.log.push(entry.clone());
            }
        }
    }

    /// The tally over the first `n` writes of the chain, at those writes.
    pub fn tally(&self, n: usize) -> Valued {
        let at = &self.log[..n.min(self.log.len())];
        Valued {
            heads: at.iter().map(|entry| entry.key.clone()).collect(),
            value: at.len() as u64,
        }
    }

    /// The answer: the chain and the refusals, and the tally over the whole chain when it is asked for.
    pub fn answer(&self, readings: &[String]) -> Answer {
        let values = readings
            .iter()
            .filter(|reading| reading.as_str() == TALLY)
            .map(|reading| (reading.clone(), self.tally(self.log.len())))
            .collect();
        Answer {
            log: self.log.clone(),
            refused: self.refused.clone(),
            values,
        }
    }
}
