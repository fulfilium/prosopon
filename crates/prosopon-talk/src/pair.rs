//! The store of signed messages that Ada and Bo hold together, and what either has of it. The pages of this crate share it.

use std::collections::{BTreeMap, BTreeSet};

use prodrome::declared::{Datum, Declaration, Declared};
use prodrome::event::{Actor, Envelope, Hash};
use prodrome::fpl::instant_of;
use prodrome::genesis::{Genesis, mk_genesis};
use prodrome::literal::{Datetime, Value, print_literal};
use prodrome::schema::Schema as _;
use prodrome::sign::{PublicKey, Secret};
use prodrome_json::FromJson;
use prosopon_store::objects::History;
use prosopon_store::people::People;
use prosopon_store::proof::{Keys, Signed, Writer, added};
use prosopon_store::run::Run;
use prosopon_store::shelf::{Folded, Recorded, Shelf};
use viewtree::Moment;
use viewtree::state::{Part, Writers};

/// Each message is a key of its own, so none replaces another.
const SCHEMA: &str = "Schema(key='id', events=(\
    Event(name='Said', fields=(Field(name='id', type=Text()), Field(name='at', type=Instant()), \
    Field(name='actor', type=Text()), Field(name='words', type=Text()))),), registers=(\
    Register(name='words', order=Discrete(), inflationary=False, writes=(Write(event='Said', field='words'),)),))";

/// What one letter carries at most, in bytes of prints.
const LETTER: usize = 64 << 10;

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

    pub(crate) const fn actor(self) -> &'static str {
        match self {
            Side::Ada => "ada",
            Side::Bo => "bo",
        }
    }
}

/// A message's place in the talk, the same for both: when it was written, in epoch ms, and the name of the write.
pub type Place = (i64, Hash);

/// A message of the talk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    pub by: Side,
    pub at: Moment,
    pub words: String,
}

/// What the two write.
pub struct Said;

impl Part for Said {
    type Value = BTreeMap<Place, Message>;
    /// A message's id, and its words.
    type Event = (String, String);
    type Key = ();
    const WRITERS: Writers = Writers::Commute;
    /// The shelf is read whole, with the names and the writers that an event alone does not have.
    fn apply(_: &mut Self::Value, _: &Self::Event) {}
    fn key(_: &Self::Event) {}
}

impl Recorded for Said {
    type Kind = Declared;
    fn print((id, words): &Self::Event, at: Datetime, actor: &str) -> Result<String, String> {
        let at = print_literal(&Value::Datetime(at));
        let words = print_literal(&Value::str(words.as_str()));
        Ok(format!(
            "Said(id='{id}', at={at}, actor='{actor}', words={words})"
        ))
    }
    fn event(said: &Declared) -> Option<Self::Event> {
        let [Datum::Text(id), _, _, Datum::Text(words)] = said.data() else {
            return None;
        };
        Some((id.clone(), words.clone()))
    }
}

impl Folded<Said, Signed> for Said {
    fn read(history: &History<'_, Declared, Signed>) -> Result<BTreeMap<Place, Message>, String> {
        let writes = history.by(history.root()).map_err(words)?;
        let said = writes.into_iter().filter_map(|write| {
            let (_, words) = Said::event(write.event)?;
            let at = instant_of(write.event.at()).and_utc().timestamp_millis();
            let by = if write.event.actor().as_str() == Side::Ada.actor() {
                Side::Ada
            } else {
                Side::Bo
            };
            let message = Message {
                by,
                at: Moment(at),
                words,
            };
            Some(((at, write.name), message))
        });
        Ok(said.collect())
    }
}

/// The beginning of the store, and the keys that write to it.
pub struct Pair {
    pub(crate) start: Genesis,
    root: Secret,
    ada: Secret,
    bo: Secret,
}

impl Pair {
    /// The store whose keys come of these seeds: the root's, Ada's and Bo's.
    ///
    /// # Errors
    /// A seed is not 64 hex digits.
    pub fn new([root, ada, bo]: &[String; 3]) -> Result<Self, String> {
        let secret = |seed: &String| Secret::new(seed).map_err(words);
        let (root, ada, bo) = (secret(root)?, secret(ada)?, secret(bo)?);
        let start = mk_genesis("talk", &root.public().as_str()[..32]).map_err(words)?;
        Ok(Self {
            start,
            root,
            ada,
            bo,
        })
    }

    pub(crate) const fn secret(&self, side: Side) -> &Secret {
        match side {
            Side::Ada => &self.ada,
            Side::Bo => &self.bo,
        }
    }

    pub(crate) fn public(&self, side: Side) -> PublicKey {
        self.secret(side).public()
    }

    /// The genesis and the keys, which each side makes again.
    ///
    /// # Errors
    /// Never, for seeds that gave keys.
    pub fn first(&self) -> Result<Vec<Envelope<Declared>>, String> {
        let key = |side: Side| Ok::<_, String>((actor(side)?, self.public(side)));
        let keys = [key(Side::Ada)?, key(Side::Bo)?];
        let begins = [Envelope::Genesis(self.start.clone())].into_iter();
        Ok(begins
            .chain(added(&self.start, &self.root, &keys))
            .collect())
    }

    /// What `side` has when it has `objects`.
    ///
    /// # Errors
    /// Never, for objects of this pair.
    pub fn shelf(
        &self,
        side: Side,
        run: Run,
        objects: Vec<Envelope<Declared>>,
    ) -> Result<Shelf<Said, Signed, People>, String> {
        let writer = Writer {
            run,
            actor: actor(side)?,
            key: Keys {
                secret: self.secret(side).clone(),
                root: self.root.public(),
                roots: BTreeSet::new(),
            },
            // A message says its instant since 1970.
            epoch: 0,
        };
        let others = [self.public(side.other())];
        Ok(Shelf::among(
            &vocabulary()?,
            writer,
            self.start.clone(),
            objects,
            others,
            LETTER,
        ))
    }
}

pub(crate) fn vocabulary() -> Result<Declaration, String> {
    Declaration::admit(SCHEMA).map_err(|refusal| refusal.detail)
}

fn actor(side: Side) -> Result<Actor, String> {
    Actor::new(side.actor()).map_err(words)
}

pub(crate) fn words(error: impl std::fmt::Display) -> String {
    error.to_string()
}
