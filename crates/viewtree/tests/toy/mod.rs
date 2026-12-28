//! A store kept as data, for the laws and the host boundary. The store of record is one chain of writes, so a set of
//! heads is the list of the writes it covers, and one set descends from another when it holds every write of it.
//! Each write marks a row.

#![allow(dead_code, reason = "each test uses part of the toy")]

use std::collections::{BTreeMap, BTreeSet};

use prodrome_json::FromJson;
use serde::Serialize;
use viewtree::replica::{
    Answered, Answers, Computed, End, Folds, Heads, Joined, Over, Own, Since, Store,
};
use viewtree::state::{Holder, Kept, ObjectKey, Part, Said, Standing, Wait, Writers};

/// The name of the toy store in a set of heads.
pub const LOG: &str = "log";

/// The holder that judges.
pub const RECORD: &str = "record";

pub fn record() -> Holder {
    Holder::Other(RECORD.to_owned())
}

/// What the store of record has said of a write.
pub fn standing(said: Said) -> Standing {
    Standing {
        device: Kept::NotYet,
        others: BTreeMap::from([(RECORD.to_owned(), said)]),
    }
}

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

/// What the store of record sends: its chain as it held it, the writes it refused in its words, and the readings
/// asked for, computed over that chain.
#[derive(Debug, Clone, PartialEq, Eq, FromJson)]
pub struct Answer {
    pub log: Vec<Entry>,
    pub refused: BTreeMap<String, String>,
    pub values: BTreeMap<String, u64>,
}

/// What the tab holds: its own writes in the order sealed, the longest chain heard, and the refusals heard.
#[derive(Debug, Clone, Default)]
pub struct Held {
    sealed: usize,
    waits: BTreeMap<ObjectKey, (Wait, BTreeSet<ObjectKey>)>,
    own: Vec<(ObjectKey, u8, u64)>,
    log: Vec<Entry>,
    refused: BTreeMap<String, String>,
}

fn keys(heads: &Heads) -> BTreeSet<String> {
    heads.get(LOG).into_iter().flatten().cloned().collect()
}

/// The heads that name a chain.
fn chain(log: &[Entry]) -> Heads {
    let names = log.iter().map(|entry| entry.key.clone()).collect();
    BTreeMap::from([(LOG.to_owned(), names)])
}

impl Held {
    fn wait_of(&self, key: &ObjectKey) -> Option<ObjectKey> {
        let mut waits = self.waits.iter();
        let wait = waits.find(|(_, (_, keys))| keys.contains(key));
        wait.map(|(mark, _)| mark.clone())
    }

    fn said(&self, key: &ObjectKey) -> Said {
        match self.refused.get(&key.0) {
            Some(words) => Said::Refused {
                words: words.clone(),
            },
            None if self.log.iter().any(|entry| entry.key == key.0) => Said::Has,
            None if self.waits.values().any(|(_, keys)| keys.contains(key)) => Said::Waits,
            None => Said::NotYet,
        }
    }
}

impl Store for Held {
    type Event = u8;
    type Letter = Vec<Entry>;
    type Answer = Answer;

    fn seal(&mut self, row: &u8, at: u64, over: Over<'_>) -> Result<ObjectKey, String> {
        // A key tells which heads its write was named over, so that a test can read it.
        let under = match over {
            Over::Screen(_) => String::new(),
            Over::Named(heads) => heads
                .values()
                .flatten()
                .fold(String::new(), |under, head| under + " over " + head),
        };
        let key = ObjectKey(format!("w{:04}{under}", self.sealed));
        self.sealed += 1;
        self.own.push((key.clone(), *row, at));
        Ok(key)
    }

    fn hold(
        &mut self,
        rows: &[u8],
        at: u64,
        over: Over<'_>,
        wait: &Wait,
    ) -> Result<ObjectKey, String> {
        let keys = rows.iter().map(|row| self.seal(row, at, over));
        let keys: BTreeSet<ObjectKey> = keys.collect::<Result<_, _>>()?;
        let mark = ObjectKey(format!("waits {}", self.sealed));
        self.waits.insert(mark.clone(), (wait.clone(), keys));
        Ok(mark)
    }

    fn waits(&self) -> Vec<(ObjectKey, Wait)> {
        let waits = self.waits.iter();
        waits
            .map(|(mark, (wait, _))| (mark.clone(), wait.clone()))
            .collect()
    }

    fn end(&mut self, mark: &ObjectKey, end: End) -> Result<(), String> {
        let ended = self.waits.remove(mark);
        match end {
            End::Out => {}
            End::Back => {
                let back = ended.into_iter().flat_map(|(_, keys)| keys);
                let back: BTreeSet<ObjectKey> = back.collect();
                self.own.retain(|(key, ..)| !back.contains(key));
            }
        }
        Ok(())
    }

    /// A tab that keeps nothing has nobody to ask before a wait ends.
    fn alone(&mut self) -> Result<(), String> {
        Ok(())
    }

    fn letters(&self) -> Result<BTreeMap<Holder, Vec<Entry>>, String> {
        let own = self.own.iter();
        let letter = own
            .filter(|(key, ..)| self.said(key) == Said::NotYet)
            .map(|(key, row, _)| Entry {
                key: key.0.clone(),
                row: *row,
            });
        Ok(BTreeMap::from([(record(), letter.collect())]))
    }

    fn gives(letter: &Vec<Entry>) -> bool {
        !letter.is_empty()
    }

    /// An answer took the letter when it leaves no write that nothing was said of. One that was made before the letter
    /// came leaves some.
    fn join(&mut self, _: &Holder, answer: &Answer) -> Result<Joined, String> {
        if answer.log.len() > self.log.len() {
            self.log.clone_from(&answer.log);
        }
        self.refused.extend(answer.refused.clone());
        let waits = |(key, ..): &(ObjectKey, u8, u64)| self.said(key) == Said::NotYet;
        Ok(if self.own.iter().any(waits) {
            Joined::Brought
        } else {
            Joined::Took
        })
    }

    fn own(&self) -> Result<Vec<Own<u8>>, String> {
        Ok(self
            .own
            .iter()
            .map(|(key, row, at)| Own {
                key: key.clone(),
                at: *at,
                event: *row,
                standing: standing(self.said(key)),
                wait: self.wait_of(key),
            })
            .collect())
    }

    fn heads(&self) -> Result<Heads, String> {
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

    fn under(
        &self,
        heads: &Heads,
        names: &BTreeSet<ObjectKey>,
    ) -> Result<BTreeSet<ObjectKey>, String> {
        let keys = keys(heads);
        let under = names.iter().filter(|name| keys.contains(&name.0));
        Ok(under.cloned().collect())
    }

    /// The record's chain has one order.
    fn since(&self, old: &Heads, new: &Heads) -> Result<Since<u8>, String> {
        let (was, is) = (keys(old), keys(new));
        let mut fresh: BTreeSet<&String> = is.difference(&was).collect();
        let log = self.log.iter().filter(|entry| fresh.remove(&entry.key));
        let events = log.map(|entry| entry.row).collect();
        Ok(if was.is_subset(&is) && fresh.is_empty() {
            Since::Over(events)
        } else {
            Since::Unknown
        })
    }
}

impl Folds<Marks> for Held {
    fn fold(&self) -> Result<Option<Answered<BTreeSet<u8>>>, String> {
        let held = self.log.iter().map(|entry| entry.row);
        let own = self
            .own
            .iter()
            .filter(|(key, ..)| !self.refused.contains_key(&key.0))
            .map(|(_, row, _)| *row);
        Ok(Some(Answered {
            heads: self.heads()?,
            value: held.chain(own).collect(),
        }))
    }
}

impl Answers<Tally> for Held {
    fn answered(answer: &Answer, reading: &str) -> Result<Option<Computed<u64>>, String> {
        Ok(Some(Computed {
            heads: chain(&answer.log),
            before: Heads::new(),
            value: answer.values.get(reading).copied(),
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
    pub fn take(&mut self, sent: &[Entry]) {
        for entry in sent {
            if entry.row >= REFUSED_FROM {
                self.refused.insert(entry.key.clone(), NO.to_owned());
            } else if !self.log.contains(entry) {
                self.log.push(entry.clone());
            }
        }
    }

    /// The answer: the chain and the refusals, and the tally over the chain when it is asked for.
    pub fn answer(&self, readings: &[String]) -> Answer {
        self.answer_at(self.log.len(), readings)
    }

    /// The answer the store gave when it held the first `n` writes of its chain.
    pub fn answer_at(&self, n: usize, readings: &[String]) -> Answer {
        let log = self.log[..n.min(self.log.len())].to_vec();
        let values = readings
            .iter()
            .filter(|reading| reading.as_str() == TALLY)
            .map(|reading| (reading.clone(), log.len() as u64))
            .collect();
        Answer {
            log,
            refused: self.refused.clone(),
            values,
        }
    }
}
