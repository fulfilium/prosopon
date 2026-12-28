//! What a holder of a store tells a page that asks: an [`Office`](crate::office::Office) of all it has, a
//! [`Thread`](crate::thread::Thread) of what the server has.

use std::collections::{BTreeMap, BTreeSet};

use prodrome::dag::Dag;
use prodrome::event::Hash;
use prodrome::exchange::{Peer, Place, Report};
use serde::{Deserialize, Serialize};

use crate::objects::{History, Objects};
use crate::proof::{Proves, Session};
use crate::server::{Posted, Stored, Value};
use crate::shelf::{Folded, Recorded};

/// What a page sends: its letter, and the readings it asks for.
#[derive(Clone, Deserialize)]
pub struct Sent {
    pub(crate) letter: Posted,
    readings: Vec<String>,
}

impl Sent {
    /// # Errors
    /// The body is not a send.
    pub fn read(body: &[u8]) -> Result<Self, String> {
        serde_json::from_slice(body).map_err(|error| error.to_string())
    }

    /// The writes sent, each as its text.
    #[must_use]
    pub fn prints(&self) -> &[String] {
        &self.letter.0.prints
    }

    pub(crate) fn names(&self) -> impl Iterator<Item = Hash> + '_ {
        let prints = self.prints().iter();
        prints.map(|print| Hash::of_bytes(print.as_bytes()))
    }
}

type Reading<R, P> =
    fn(&History<'_, <R as Recorded>::Kind, P>) -> Result<serde_json::Value, String>;

/// The values that a holder computes for its pages, each by the name that a page asks for it with.
pub struct Readings<R: Recorded, P: Proves = Session>(BTreeMap<&'static str, Reading<R, P>>);

// By hand: a derive would ask the markers `R` and `P` themselves to have these.
impl<R: Recorded, P: Proves> Clone for Readings<R, P> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<R: Recorded, P: Proves> Default for Readings<R, P> {
    fn default() -> Self {
        Self(BTreeMap::new())
    }
}

impl<R: Recorded, P: Proves> Readings<R, P> {
    /// These, and `F` by `name`.
    #[must_use]
    pub fn reading<F: Folded<R, P, Value: Serialize>>(mut self, name: &'static str) -> Self {
        self.0.insert(name, |history| {
            serde_json::to_value(F::read(history)?).map_err(|error| error.to_string())
        });
        self
    }

    /// Whether `sent` asks for one of them.
    pub(crate) fn asked(&self, sent: &Sent) -> bool {
        let mut names = sent.readings.iter();
        names.any(|name| self.0.contains_key(name.as_str()))
    }
}

/// To whom a holder speaks.
pub(crate) enum To<'a> {
    /// A page that has said nothing. It gets these readings.
    First(&'a [String]),
    /// The writer of the letter. It hears why each of these is refused, where it is.
    Writer(&'a Sent, BTreeSet<Hash>),
}

/// The letter about `part`, which is some or all of the history of `objects`, and the values at it. A reading that is not
/// among `readings` has no value.
///
/// `place` numbers what a holder says. Two answers with one number state the same history, for two letters: a holder
/// remembers no page, so it has no other count.
pub(crate) fn tell<R: Recorded, P: Proves>(
    objects: &Objects<R::Kind, P>,
    part: &Dag<R::Kind>,
    place: Place,
    readings: &Readings<R, P>,
    to: &To<'_>,
) -> Result<Stored, String> {
    let mut page = Peer::new(place.run, []);
    let (asked, refused) = match to {
        To::First(asked) => (*asked, BTreeMap::new()),
        To::Writer(sent, names) => {
            page.hear(sent.letter.0.report.clone());
            let refused = objects.refused();
            let refused = names.iter().filter_map(|name| {
                let words = refused.get(name)?;
                Some((name.to_hex(), words.clone()))
            });
            (sent.readings.as_slice(), refused.collect())
        }
    };
    let mut letter = page
        .begin(part, |name| Dag::print(part, name), usize::MAX)
        .map_err(|error| error.to_string())?;
    let (Report::Begin { place: at, .. } | Report::Answer { place: at, .. }) = &mut letter.report;
    *at = place;
    let read = objects.over(part);
    let values = asked
        .iter()
        .filter_map(|name| readings.0.get_key_value(name.as_str()))
        .map(|(name, fold)| Ok(((*name).to_owned(), Value(fold(&read)?))))
        .collect::<Result<_, String>>()?;
    Ok(Stored {
        letter: Posted(letter),
        refused,
        values,
    })
}
