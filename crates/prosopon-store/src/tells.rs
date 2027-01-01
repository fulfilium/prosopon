//! What a holder of a store tells a page that asks: an [`Office`](crate::office::Office) of all it has, a
//! [`Thread`](crate::thread::Thread) of what the server has.

use std::collections::{BTreeMap, BTreeSet};

use prodrome::dag::Dag;
use prodrome::event::{Envelope, Hash, parents_of};
use prodrome::exchange::{Peer, Place, Report};
use prodrome::schema::Schema;
use serde::{Deserialize, Serialize};
use viewtree::replica::{Holds, Needs};

use crate::objects::{History, Objects};
use crate::proof::{Proves, Session};
use crate::server::{Posted, Stored, Value};
use crate::shelf::{Folded, Recorded};

/// What a page sends: its letter, and what it needs in the answer.
#[derive(Clone, Deserialize)]
pub struct Sent {
    pub(crate) letter: Posted,
    needs: Needs,
}

impl Sent {
    /// # Errors
    /// The body is not a send.
    pub fn read(body: &[u8]) -> Result<Self, String> {
        serde_json::from_slice(body).map_err(|error| error.to_string())
    }

    /// The objects sent, each as its text.
    #[must_use]
    pub fn prints(&self) -> &[String] {
        &self.letter.0.prints
    }

    pub(crate) fn names(&self) -> impl Iterator<Item = Hash> + '_ {
        let prints = self.prints().iter();
        prints.map(|print| Hash::of_bytes(print.as_bytes()))
    }

    /// The number of the newest answer of `run` that the writer had heard, if it had heard one.
    pub(crate) fn heard(&self, run: &Hash) -> Option<u64> {
        match &self.letter.0.report {
            Report::Begin { heard, .. } => heard.get(run).copied(),
            Report::Answer { heard, .. } => (heard.run == *run).then_some(heard.at),
        }
    }
}

/// Every name that `report` states.
pub(crate) fn names(report: &Report) -> impl Iterator<Item = &Hash> {
    let (Report::Begin { both, more, .. } | Report::Answer { both, more, .. }) = report;
    both.iter().chain(more)
}

/// A value of a history, and the names of the writes about each thing that it shows.
type Reading<R, P> = fn(
    &History<'_, <R as Recorded>::Kind, P>,
) -> Result<(serde_json::Value, BTreeSet<Hash>), String>;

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
            let value = F::read(history)?;
            let shown = history.dag().objects().iter().filter(|(_, object)| {
                let event = object.event().and_then(R::event);
                event.is_some_and(|event| F::shows(&value, &F::key(&event)))
            });
            let shown = shown.map(|(name, _)| *name).collect();
            let value = serde_json::to_value(value).map_err(|error| error.to_string())?;
            Ok((value, shown))
        });
        self
    }

    /// Whether `sent` asks for one of them.
    pub(crate) fn asked(&self, sent: &Sent) -> bool {
        let mut names = sent.needs.readings.iter();
        names.any(|name| self.0.contains_key(name.as_str()))
    }
}

/// To whom a holder speaks.
pub(crate) enum To<'a> {
    /// A page that has said nothing but what it needs.
    First(&'a Needs),
    /// The writer of the letter. It hears why each of these is refused, where it is.
    Writer(&'a Sent, BTreeSet<Hash>),
}

impl To<'_> {
    /// As [`Sent::heard`].
    pub(crate) fn heard(&self, run: &Hash) -> Option<u64> {
        match self {
            Self::First(_) => None,
            Self::Writer(sent, _) => sent.heard(run),
        }
    }
}

/// The objects of `part` that a page needs which shows what the writes `shown` are about: each write about a thing that
/// one of `shown` or `since` is about, who signs for whom, and what these rest on. `since` is what came after the page
/// last heard, and a key that was taken back is told only then, because what it rests on is every write of that key.
/// A snapshot is not among them: it rests on the whole store.
fn needed<E: Schema>(
    part: &Dag<E>,
    shown: &BTreeSet<Hash>,
    since: &BTreeSet<Hash>,
) -> BTreeSet<Hash> {
    let object = |name: &Hash| match part.get(name) {
        Some(Envelope::Signed(signed)) => part.get(&signed.object),
        object => object,
    };
    let about = shown.iter().chain(since).filter_map(object);
    let about: BTreeSet<&E::Key> = about.filter_map(Envelope::event).map(Schema::key).collect();
    let needs = |name: &Hash| match part.get(name) {
        Some(Envelope::Genesis(_) | Envelope::KeyAdded(_)) => true,
        Some(Envelope::KeyRevoked(_)) => since.contains(name),
        Some(Envelope::Snapshot(_) | Envelope::Signed(_)) | None => false,
        Some(object @ (Envelope::Change(_) | Envelope::Sealed { .. } | Envelope::Woven { .. })) => {
            object
                .event()
                .is_some_and(|event| about.contains(event.key()))
        }
    };
    let named = part.objects().iter().filter(|(name, object)| match object {
        Envelope::Signed(signed) => needs(&signed.object),
        _ => needs(name),
    });
    part.closure(named.map(|(name, _)| *name))
}

/// Those of `names` that none of them rests on.
fn last<E: Schema>(part: &Dag<E>, names: &BTreeSet<Hash>) -> BTreeSet<Hash> {
    let beneath = names.iter().filter_map(|name| part.get(name));
    let beneath: BTreeSet<Hash> = beneath.flat_map(parents_of).collect();
    names - &beneath
}

/// The letter about `part`, which is some or all of the history of `objects`, and the values at it. A reading that is not
/// among `readings` has no value. `since` is what came after the place that the page last heard of, if it did.
///
/// `place` numbers what a holder says. Two answers with one number state the same history, for two letters: a holder
/// remembers no page, so it has no other count.
pub(crate) fn tell<R: Recorded, P: Proves>(
    objects: &Objects<R::Kind, P>,
    part: &Dag<R::Kind>,
    place: Place,
    since: Option<&[Hash]>,
    readings: &Readings<R, P>,
    to: &To<'_>,
) -> Result<Stored, String> {
    let mut page = Peer::new(place.run, []);
    let (needs, refused) = match to {
        To::First(needs) => (*needs, BTreeMap::new()),
        To::Writer(sent, names) => {
            page.hear(sent.letter.0.report.clone());
            let refused = objects.refused();
            let refused = names.iter().filter_map(|name| {
                let words = refused.get(name)?;
                Some((name.to_hex(), words.clone()))
            });
            (&sent.needs, refused.collect())
        }
    };
    let mut letter = page
        .begin(part, |name| Dag::print(part, name), usize::MAX)
        .map_err(|error| error.to_string())?;
    let read = objects.over(part);
    let (mut values, mut shown) = (BTreeMap::new(), BTreeSet::new());
    let asked = needs.readings.iter();
    for (name, fold) in asked.filter_map(|name| readings.0.get_key_value(name.as_str())) {
        let (value, about) = fold(&read)?;
        values.insert((*name).to_owned(), Value(value));
        shown.extend(about);
    }
    let (Report::Begin {
        place: at,
        both,
        more,
        ..
    }
    | Report::Answer {
        place: at,
        both,
        more,
        ..
    }) = &mut letter.report;
    *at = place;
    let before = match needs.holds {
        Holds::Everything => BTreeSet::new(),
        Holds::Shown => {
            let new = since.unwrap_or_default().iter().copied();
            let new = new.filter(|name| part.holds(name)).collect();
            let all = needed(part, &shown, &new);
            // The page names its refused writes and not what they rest on, so it hears that this holder has that. A
            // holder need not keep a write that it refused, so what it rests on is read from its text.
            let sent = match to {
                To::First(_) => BTreeSet::new(),
                To::Writer(sent, names) => {
                    let texts = sent.prints().iter().map(String::as_str);
                    let texts = Dag::<R::Kind>::from_texts(objects.vocabulary(), texts);
                    let beneath = texts.held().flat_map(|(_, object)| parents_of(object));
                    objects.held().closure(names.iter().copied().chain(beneath))
                }
            };
            let theirs: BTreeSet<Hash> = part.closure(both.iter().copied());
            let theirs = sent
                .into_iter()
                .filter(|name| part.holds(name))
                .chain(theirs)
                .collect();
            let known = &all | &theirs;
            letter
                .prints
                .retain(|print| all.contains(&Hash::of_bytes(print.as_bytes())));
            // A page that lacks what a name rests on cannot tell what is beneath it, so it hears the last of what it gets.
            more.extend(last(part, &known).difference(both));
            match since {
                // The page's value can count one of `both` that the page finds under none of the heads of the value.
                Some(_) => last(part, &(&known - &new)),
                None => BTreeSet::new(),
            }
        }
    };
    Ok(Stored {
        letter: Posted(letter),
        refused,
        values,
        before: before.into_iter().map(Hash::to_hex).collect(),
    })
}
