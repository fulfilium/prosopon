//! One store of signed messages between Ada and Bo, and what either has of it. The pages of this crate share it.

use std::collections::{BTreeMap, BTreeSet};

use chrono::DateTime;
use prodrome::declared::{Datum, Declaration, Declared};
use prodrome::event::{Actor, Envelope, Hash, parse_event, seal_hash};
use prodrome::fpl::{datetime_of, instant_of};
use prodrome::genesis::{Genesis, mk_genesis};
use prodrome::literal::{ProdromeError, Value, print_literal};
use prodrome::schema::Schema;
use prodrome::sign::{PublicKey, Secret};
use prodrome_json::FromJson;
use prosopon_store::signed::{Holder, Shelf, added};
use viewtree::Moment;

/// Each message is a key of its own, so none replaces another.
const SCHEMA: &str = "Schema(key='id', events=(\
    Event(name='Said', fields=(Field(name='id', type=Text()), Field(name='at', type=Instant()), \
    Field(name='actor', type=Text()), Field(name='words', type=Text()))),), registers=(\
    Register(name='words', order=Discrete(), inflationary=False, writes=(Write(event='Said', field='words'),)),))";

/// One of the two.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, FromJson)]
pub enum Side {
    Ada,
    Bo,
}

impl Side {
    #[must_use]
    pub const fn other(self) -> Self {
        match self {
            Side::Ada => Side::Bo,
            Side::Bo => Side::Ada,
        }
    }

    /// The name a person reads.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Side::Ada => "Ada",
            Side::Bo => "Bo",
        }
    }

    const fn actor(self) -> &'static str {
        match self {
            Side::Ada => "ada",
            Side::Bo => "bo",
        }
    }
}

/// A message of the store, and who has it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Said {
    pub by: Side,
    pub at: Moment,
    pub words: String,
    /// The device the page is on has it.
    pub kept: Has,
    /// The other side has said that it has it.
    pub reached: Has,
}

/// Whether somebody has a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Has {
    It,
    NotYet,
}

/// The beginning of the store, and the keys that write to it.
pub(crate) struct Pair {
    pub(crate) schema: Declaration,
    pub(crate) start: Genesis,
    /// The genesis and the keys, which each side makes again.
    pub(crate) first: Vec<Envelope<Declared>>,
    pub(crate) root: PublicKey,
    ada: Secret,
    bo: Secret,
}

impl Pair {
    /// The store whose keys come of these seeds: the root's, Ada's and Bo's.
    pub(crate) fn new([root, ada, bo]: &[String; 3]) -> Result<Self, ProdromeError> {
        let (root, ada, bo) = (Secret::new(root)?, Secret::new(ada)?, Secret::new(bo)?);
        let schema =
            Declaration::admit(SCHEMA).map_err(|refusal| ProdromeError::invalid(refusal.detail))?;
        let start = mk_genesis("talk", &root.public().as_str()[..32])?;
        let keys = [
            (Actor::new(Side::Ada.actor())?, ada.public()),
            (Actor::new(Side::Bo.actor())?, bo.public()),
        ];
        let first = [Envelope::Genesis(start.clone())]
            .into_iter()
            .chain(added::<Declared>(&start, &root, &keys))
            .collect();
        Ok(Self {
            schema,
            start,
            first,
            root: root.public(),
            ada,
            bo,
        })
    }

    pub(crate) fn genesis(&self) -> Hash {
        seal_hash(&Envelope::<Declared>::Genesis(self.start.clone()))
    }

    pub(crate) const fn secret(&self, side: Side) -> &Secret {
        match side {
            Side::Ada => &self.ada,
            Side::Bo => &self.bo,
        }
    }

    /// What `side` has when it has `objects`.
    pub(crate) fn shelf(&self, side: Side, objects: Vec<Envelope<Declared>>) -> Shelf<Declared> {
        Shelf::new(
            self.schema.clone(),
            self.start.clone(),
            self.secret(side).clone(),
            [self.root.clone()],
            objects,
            [self.secret(side.other()).public()],
        )
    }
}

/// The message `id`, which `by` writes at `at`, in epoch ms.
pub(crate) fn said(
    schema: &Declaration,
    id: &str,
    at: i64,
    by: Side,
    words: &str,
) -> Result<Declared, ProdromeError> {
    let at = DateTime::from_timestamp_millis(at)
        .ok_or_else(|| ProdromeError::invalid("past the calendar"))?;
    let at = print_literal(&Value::Datetime(datetime_of(at.naive_utc())?));
    let words = print_literal(&Value::str(words));
    let actor = by.actor();
    let event = format!("Said(id='{id}', at={at}, actor='{actor}', words={words})");
    parse_event::<Declared>(schema, &event)
}

/// The messages that `shelf` has, by when each was written.
pub(crate) fn messages(
    schema: &Declaration,
    root: &PublicKey,
    shelf: &Shelf<Declared>,
) -> Result<BTreeMap<(i64, Hash), Said>, ProdromeError> {
    let has = |with: &BTreeSet<Holder>, wanted: fn(&Holder) -> bool| {
        if with.iter().any(wanted) {
            Has::It
        } else {
            Has::NotYet
        }
    };
    let mut messages = BTreeMap::new();
    for write in shelf.by(root)? {
        for slot in schema.registers() {
            if let Some(Datum::Text(words)) = write.event.written(slot) {
                let at = instant_of(write.event.at()).and_utc().timestamp_millis();
                let by = if write.event.actor().as_str() == Side::Ada.actor() {
                    Side::Ada
                } else {
                    Side::Bo
                };
                let said = Said {
                    by,
                    at: Moment(at),
                    words: words.clone(),
                    kept: has(&write.with, |of| matches!(of, Holder::Device)),
                    reached: has(&write.with, |of| matches!(of, Holder::Key(_))),
                };
                messages.insert((at, write.name), said);
            }
        }
    }
    Ok(messages)
}
