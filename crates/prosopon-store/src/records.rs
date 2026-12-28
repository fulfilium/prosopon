//! A shared part that keeps records by name: a write puts a record under a name or takes the name's record out.

use std::collections::BTreeMap;
use std::convert::Infallible;
use std::fmt::{Debug, Display};
use std::marker::PhantomData;
use std::num::NonZeroU32;

use prodrome::event::{Actor, canonical};
use prodrome::fold::sole::{One, Only, Whole};
use prodrome::literal::codec::{self, Constructor, Fields, Literal, Record};
use prodrome::literal::{Datetime, ProdromeError, Value};
use prodrome::schema::Schema;
use prodrome::schema::headed::{Body, Event, Stored};
use viewtree::state::{Part, Writers};

use crate::objects::History;
use crate::proof::Session;
use crate::shelf::{Folded, Recorded};

/// A record kept under a name.
pub trait Kept: Record + Clone + Debug + PartialEq + Send + Sync + 'static {
    /// The kind of its stored events.
    const KIND: &'static str;
    /// The field of a stored event that holds the name, unlike every field of the record.
    const NAMED: &'static str;
}

/// How a record stores a count that is not zero, or an optional one: `#[literal(with = records::not_zero)]`.
pub mod not_zero {
    use super::{Display, Literal, NonZeroU32, ProdromeError, Value};

    /// A field that [`not_zero`](self) stores.
    pub trait NotZero: Sized {
        fn to_value(&self) -> Value;

        /// # Errors
        /// The value is no natural number that fits the field, or it is zero.
        fn from_field(value: Value, context: &dyn Display) -> Result<Self, ProdromeError>;
    }

    impl NotZero for NonZeroU32 {
        fn to_value(&self) -> Value {
            self.get().to_value()
        }

        fn from_field(value: Value, context: &dyn Display) -> Result<Self, ProdromeError> {
            Self::new(u32::from_field(value, context)?)
                .ok_or_else(|| ProdromeError::invalid(format!("{context} is zero")))
        }
    }

    impl<T: NotZero> NotZero for Option<T> {
        fn to_value(&self) -> Value {
            self.as_ref().map_or(Value::None, NotZero::to_value)
        }

        fn from_field(value: Value, context: &dyn Display) -> Result<Self, ProdromeError> {
            match value {
                Value::None => Ok(None),
                other => T::from_field(other, context).map(Some),
            }
        }
    }

    pub fn to_value<T: NotZero>(field: &T) -> Value {
        field.to_value()
    }

    /// # Errors
    /// The field does not read; see [`NotZero::from_field`].
    pub fn from_field<T: NotZero>(value: Value, context: &dyn Display) -> Result<T, ProdromeError> {
        T::from_field(value, context)
    }
}

/// What one write says of a name.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Entry<R> {
    Put(R),
    Remove,
}

/// One write.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Change<R> {
    pub id: String,
    pub entry: Entry<R>,
}

/// The records by name: a shared part of a page.
pub struct Records<R>(PhantomData<fn() -> R>);

/// The most fields a stored event has; a record with more does not compile.
const FIELDS: usize = 32;

/// The names of the fields of a stored `Put`, and how many there are.
struct Names<R>(PhantomData<R>);

impl<R: Kept> Names<R> {
    const PUT: ([&'static str; FIELDS], usize) = {
        let mut names = [""; FIELDS];
        (names[0], names[1], names[2]) = (R::NAMED, "at", "actor");
        let own = R::CONSTRUCTOR.1;
        let mut at = 0;
        while at < own.len() {
            assert!(
                !same(own[at], R::NAMED) && !same(own[at], "at") && !same(own[at], "actor"),
                "a field of a kept record is named like a field of its event"
            );
            names[3 + at] = own[at];
            at += 1;
        }
        (names, 3 + own.len())
    };
    const EVENTS: &'static [Constructor] = &[
        ("Put", Self::PUT.0.split_at(Self::PUT.1).0),
        ("Removed", &[R::NAMED, "at", "actor"]),
    ];
}

const fn same(one: &str, other: &str) -> bool {
    let (one, other) = (one.as_bytes(), other.as_bytes());
    let mut at = 0;
    while at < one.len() && at < other.len() && one[at] == other[at] {
        at += 1;
    }
    at == one.len() && at == other.len()
}

impl<R: Kept> Body for Entry<R> {
    type Key = String;
    type Register = Only;
    type Registers<'a> = One<'a, Whole<Event<Entry<R>>>>;
    type Refusal = Infallible;

    fn writes(&self) -> impl Iterator<Item = Only> {
        Some(Only).into_iter()
    }
}

impl<R: Kept> Stored for Entry<R> {
    const NAME: &'static str = R::KIND;
    const EVENTS: &'static [Constructor] = Names::<R>::EVENTS;

    fn fields(&self) -> (Constructor, Vec<Value>) {
        match self {
            Self::Put(record) => (Self::EVENTS[0], record.values()),
            Self::Remove => (Self::EVENTS[1], Vec::new()),
        }
    }

    fn parse(fields: &mut Fields) -> Result<(<Self as Body>::Key, Self), ProdromeError> {
        let entry = match fields.name() {
            "Put" => Self::Put(R::from_call(fields.call())?),
            "Removed" => Self::Remove,
            other => return Err(codec::no_arm(Self::NAME, other)),
        };
        Ok((fields.get(R::NAMED)?, entry))
    }
}

impl<R: Kept> Records<R> {
    /// `write` beside the write that takes it back from `value`, for [`viewtree::state::Update::undoable`]; none
    /// when `write` takes out a name that holds nothing.
    #[must_use]
    pub fn with_inverse(
        value: &BTreeMap<String, R>,
        write: Change<R>,
    ) -> Option<(Change<R>, Change<R>)> {
        let before = match (value.get(&write.id), &write.entry) {
            (Some(record), _) => Entry::Put(record.clone()),
            (None, Entry::Put(_)) => Entry::Remove,
            (None, Entry::Remove) => return None,
        };
        let inverse = Change {
            id: write.id.clone(),
            entry: before,
        };
        Some((write, inverse))
    }
}

impl<R: Kept> Part for Records<R> {
    type Value = BTreeMap<String, R>;
    type Event = Change<R>;
    type Key = String;
    const WRITERS: Writers = Writers::MultiValue;

    fn apply(value: &mut Self::Value, change: &Change<R>) {
        match &change.entry {
            Entry::Put(record) => {
                value.insert(change.id.clone(), record.clone());
            }
            Entry::Remove => {
                value.remove(&change.id);
            }
        }
    }

    fn key(change: &Change<R>) -> String {
        change.id.clone()
    }
}

impl<R: Kept> Recorded for Records<R> {
    type Kind = Event<Entry<R>>;

    fn print(change: &Change<R>, at: Datetime, actor: &str) -> Result<String, String> {
        let actor = Actor::new(actor).map_err(|refused| refused.to_string())?;
        let Ok(event) = Event::new(change.id.clone(), at, actor, change.entry.clone());
        Ok(canonical(&event))
    }

    fn event(recorded: &Self::Kind) -> Option<Change<R>> {
        Some(Change {
            id: recorded.key().clone(),
            entry: recorded.body().clone(),
        })
    }
}

impl<R: Kept> Folded<Self> for Records<R> {
    fn read(history: &History<'_, Event<Entry<R>>, Session>) -> Result<Self::Value, String> {
        let mut value = BTreeMap::new();
        for change in history.events()?.filter_map(Self::event) {
            Self::apply(&mut value, &change);
        }
        Ok(value)
    }
}

#[cfg(test)]
mod tests {
    use prodrome::literal::codec::Literal;
    use prodrome::schema::headed::Constructors;
    use proptest::prelude::*;
    use viewtree::replica::{Over, Store};

    use super::*;
    use crate::proof::{Session, Writer};
    use crate::run::Run;
    use crate::server::{Server, opening_named};
    use crate::shelf::Shelf;

    #[derive(Clone, Debug, PartialEq, Literal)]
    struct Count {
        of: u32,
    }

    impl Kept for Count {
        const KIND: &'static str = "Count";
        const NAMED: &'static str = "item";
    }

    fn count() -> impl Strategy<Value = Count> {
        (0..3_u32).prop_map(|of| Count { of })
    }

    proptest! {
        #[test]
        fn a_write_and_then_its_inverse_read_as_before(
            value in prop::collection::btree_map("[ab]", count(), 0..3),
            id in "[abc]",
            record in prop::option::of(count()),
        ) {
            let entry = record.map_or(Entry::Remove, Entry::Put);
            let write = Change { id, entry };
            let mut after = value.clone();
            match Records::with_inverse(&value, write.clone()) {
                Some((write, inverse)) => {
                    prop_assert_eq!(Records::<Count>::key(&write), Records::<Count>::key(&inverse));
                    Records::apply(&mut after, &write);
                    Records::apply(&mut after, &inverse);
                }
                None => Records::apply(&mut after, &write),
            }
            prop_assert_eq!(after, value);
        }

        #[test]
        fn a_sealed_write_is_read_back_from_its_text(
            id in "[abc]",
            record in prop::option::of(count()),
            at in 0..1000_u64,
        ) {
            let genesis = opening_named::<Records<Count>>("example.test").expect("prints");
            let ada = Writer::session(Run::from([1; 32]), "ada", 7).expect("an actor");
            let mut shelf = Shelf::<Records<Count>, Session, Server>::open(&Constructors::default(), ada, &genesis, &prosopon::Device::Barred).expect("reads");
            let write = Change { id, entry: record.map_or(Entry::Remove, Entry::Put) };
            let key = shelf.seal(&write, at, Over::Screen(&shelf.heads().expect("heads"))).expect("seals");
            let read: Vec<_> = shelf
                .own()
                .expect("reads")
                .into_iter()
                .map(|own| (own.key, own.at, own.event))
                .collect();
            prop_assert_eq!(read, vec![(key, at, write)]);
        }
    }
}
