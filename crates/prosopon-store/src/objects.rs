//! The objects that a program holds of one store, those that were refused among them, and the history that is left. A
//! [`Shelf`](crate::shelf::Shelf) and an [`Office`](crate::office::Office) each hold one.

use std::collections::{BTreeMap, BTreeSet};

use chrono::DateTime;
use prodrome::change::mk_change;
use prodrome::dag::Dag;
use prodrome::event::{Envelope, Hash, parents_of, parse_event, seal_hash};
use prodrome::fold::{Product, read};
use prodrome::literal::{Datetime, ProdromeError};
use prodrome::policy::{Policy, Standing as Bound};
use prodrome::registers::{deps_for, fold};
use prodrome::schema::Schema;
use prodrome::sign::{Proof, PublicKey};

use crate::covers::refusals;
use crate::proof::{Proven, Proves, Signed, Writer};
use crate::shelf::Recorded;

/// What one program holds of the store that `genesis` begins. An object is named by its bytes and taking is union, so
/// two that have heard the same hold the same, in any order of arrival.
pub struct Objects<E: Schema, P: Proves> {
    vocabulary: E::Vocabulary,
    genesis: Hash,
    writer: Writer<P>,
    /// The part of no objects. Each part starts as a copy of it, so all of them share the signatures checked.
    none: Proven<E, P>,
    /// Every object, the refused ones too.
    held: Proven<E, P>,
    /// `held` without the refused objects and what rests on them.
    history: Dag<E>,
    /// The greatest of the words that each object was refused in: the order of the refusals does not matter.
    refused: BTreeMap<Hash, String>,
}

impl<E: Schema, P: Proves> Clone for Objects<E, P> {
    fn clone(&self) -> Self {
        Self {
            vocabulary: self.vocabulary.clone(),
            genesis: self.genesis,
            writer: self.writer.clone(),
            none: self.none.clone(),
            held: self.held.clone(),
            history: self.history.clone(),
            refused: self.refused.clone(),
        }
    }
}

impl<E: Schema, P: Proves> Objects<E, P> {
    pub(crate) fn new(vocabulary: E::Vocabulary, writer: Writer<P>, genesis: Hash) -> Self {
        let none = Proven::new(&writer.key);
        Self {
            vocabulary,
            genesis,
            held: none.clone(),
            none,
            writer,
            history: Dag::from_iter([]),
            refused: BTreeMap::new(),
        }
    }

    pub(crate) fn writer(&self) -> &Writer<P> {
        &self.writer
    }

    pub(crate) fn genesis(&self) -> &Hash {
        &self.genesis
    }

    /// The part of no objects.
    pub(crate) fn none(&self) -> &Proven<E, P> {
        &self.none
    }

    pub(crate) fn held(&self) -> &Dag<E> {
        self.held.dag()
    }

    pub(crate) fn history(&self) -> &Dag<E> {
        &self.history
    }

    /// Whether what is held proves that the write `name` is its actor's.
    pub(crate) fn proves(&self, name: &Hash) -> bool {
        self.held.proves(&self.writer.key, name)
    }

    pub(crate) fn wrote(&self, name: &Hash, event: &E) -> bool {
        *event.actor() == self.writer.actor && self.proves(name)
    }

    /// Those that a holder refused, with the words.
    pub(crate) fn refused(&self) -> &BTreeMap<Hash, String> {
        &self.refused
    }

    /// The history as a fold reads it.
    pub(crate) fn read(&self) -> History<'_, E, P> {
        self.over(&self.history)
    }

    /// `dag`, some of the objects held, as a fold reads it.
    pub(crate) fn over<'a>(&'a self, dag: &'a Dag<E>) -> History<'a, E, P> {
        History { objects: self, dag }
    }

    pub(crate) fn hold(&mut self, object: Envelope<E>) -> Hash {
        let name = seal_hash(&object);
        self.grow([(name, object)].into());
        name
    }

    fn grow(&mut self, arrived: BTreeMap<Hash, Envelope<E>>) {
        self.history.grow(arrived.clone());
        self.held.grow(arrived);
    }

    /// Whether `object` is of the store that these objects are of. A signature is of the store of what it signs.
    fn is_of_it(&self, name: &Hash, object: &Envelope<E>) -> bool {
        match object {
            Envelope::Genesis(_) => *name == self.genesis,
            Envelope::Sealed { .. }
            | Envelope::Woven { .. }
            | Envelope::Change(_)
            | Envelope::Snapshot(_)
            | Envelope::Signed(_)
            | Envelope::KeyAdded(_)
            | Envelope::KeyRevoked(_) => object.genesis().is_none_or(|of| *of == self.genesis),
        }
    }

    /// Joins `texts`, each under the name that it has once it is read. A text that is no object, or one of another
    /// store, is dropped alone.
    pub(crate) fn take(&mut self, texts: impl IntoIterator<Item = impl Into<Vec<u8>>>) {
        self.join(texts, BTreeMap::new());
    }

    /// Joins `texts`, and the words that objects were refused in.
    pub(crate) fn join(
        &mut self,
        texts: impl IntoIterator<Item = impl Into<Vec<u8>>>,
        refused: BTreeMap<Hash, String>,
    ) {
        let before = self.refused.clone();
        for (name, words) in refused {
            let held = self.refused.entry(name).or_default();
            *held = words.max(std::mem::take(held));
        }
        let arrived = Dag::from_texts(&self.vocabulary, texts);
        let arrived = arrived
            .held()
            .filter(|(name, object)| !self.held().holds(name) && self.is_of_it(name, object));
        let arrived: BTreeMap<_, _> = arrived
            .map(|(name, object)| (*name, object.clone()))
            .collect();
        if self.refused == before && !arrived.keys().any(|name| before.contains_key(name)) {
            self.grow(arrived);
        } else {
            self.held.grow(arrived);
            let held = self.held().held();
            self.history = held.map(|(name, object)| (*name, object.clone())).collect();
            self.history.refuse(self.refused.clone());
            self.history = self.history.interior();
        }
    }

    /// Every object that is held and refused, with the words, and each object that rests on one, in the same words.
    pub(crate) fn refusals(&self) -> BTreeMap<Hash, String> {
        // Among people nothing is ever refused, and the walk is over the whole history.
        if self.refused.is_empty() {
            return BTreeMap::new();
        }
        refusals(&self.history)
    }

    /// The writer's own writes among the objects held, refused ones too. It is read from the objects, so a write is
    /// still theirs after a reload.
    pub(crate) fn written(&self) -> Result<Vec<Written<'_, E>>, String> {
        made(self.held(), |name, event| self.wrote(name, event))
    }

    /// Refuses `name` in `words`, before it is held.
    pub(crate) fn refuse(&mut self, name: Hash, words: String) {
        self.refused.insert(name, words);
    }

    /// Writes `event`, made when the page's clock reads `at`, over what the person saw: the history that `saw` names,
    /// and their own writes that nobody refused, with what these rest on.
    pub(crate) fn seal<R: Recorded<Kind = E>>(
        &mut self,
        event: &R::Event,
        at: u64,
        saw: impl IntoIterator<Item = Hash>,
    ) -> Result<Hash, String> {
        let written = self.written()?;
        let instant = after(&written, self.writer.epoch.saturating_add(at))?;
        let own = written.iter().map(|own| own.name);
        let saw = self.history.closure(saw.into_iter().chain(own));
        let print = R::print(event, instant, self.writer.actor.as_str())?;
        self.write(&print, &saw).map_err(|e| e.to_string())
    }

    /// Writes the event with this print. It stands over the writes among `saw` that it replaces.
    fn write(&mut self, print: &str, saw: &BTreeSet<Hash>) -> Result<Hash, ProdromeError> {
        let event: E = parse_event(&self.vocabulary, print)?;
        let store = self.history.key(&self.genesis);
        let mut nodes = self.history.nodes()?;
        nodes.retain(|node| saw.contains(node.name()));
        let deps = deps_for(&fold(&nodes), &store, &event)?;
        let change = self.hold(Envelope::Change(mk_change(self.genesis, deps, event)?));
        P::prove(self, &change)?;
        Ok(change)
    }
}

/// A history as a fold reads it. What proves its writes is all that the program holds.
pub struct History<'a, E: Schema, P: Proves> {
    objects: &'a Objects<E, P>,
    dag: &'a Dag<E>,
}

/// An event that a trusted key proves.
#[derive(Debug)]
pub struct Write<'a, E> {
    pub name: Hash,
    pub event: &'a E,
}

impl<'a, E: Schema, P: Proves> History<'a, E, P> {
    #[must_use]
    pub fn dag(&self) -> &'a Dag<E> {
        self.dag
    }

    /// The events. A write comes after those that it rests on.
    ///
    /// # Errors
    /// An object rests on itself.
    pub fn events(&self) -> Result<impl Iterator<Item = &'a E> + use<'a, E, P>, String> {
        let names = self.dag.linearise().map_err(|e| e.to_string())?;
        let dag = self.dag;
        Ok(names.iter().filter_map(|name| dag.get(name)?.event()))
    }
}

/// Every object that a proof proves binds, and no other.
struct Under<'p>(&'p Proof);

impl<E: Schema> Policy<E> for Under<'_> {
    fn standing(&self, object: &Hash, _: &E) -> Bound {
        if self.0.proves(object) {
            Bound::Binds
        } else {
            Bound::Claims
        }
    }
}

impl<'a, E: Schema> History<'a, E, Signed> {
    /// The writer's own root, under which the shelf reads the person's own writes.
    #[must_use]
    pub fn root(&self) -> &'a PublicKey {
        &self.objects.writer.key.root
    }

    /// Every root that the shelf reads under, the writer's too.
    pub fn roots(&self) -> impl Iterator<Item = &'a PublicKey> {
        self.objects.held.proof().roots()
    }

    /// The events that `root` proves. A write comes after those that it rests on. One root at a time: with two in one
    /// list, each could speak for the other. A key that is not one of the roots of the shelf proves none.
    ///
    /// # Errors
    /// None on objects that were read from their texts: no object rests on itself.
    pub fn by(&self, root: &PublicKey) -> Result<Vec<Write<'a, E>>, ProdromeError> {
        let Some(proof) = self.objects.held.proof().under(root) else {
            return Ok(Vec::new());
        };
        let proved = self
            .dag
            .linearise()?
            .iter()
            .filter(|name| proof.proves(name));
        let write = |name: &Hash| {
            let event = self.dag.get(name)?.event()?;
            Some(Write { name: *name, event })
        };
        Ok(proved.filter_map(write).collect())
    }

    /// Those of [`History::by`] that stand. No later write that `root` proves replaced them. There are two where two
    /// people wrote apart.
    ///
    /// # Errors
    /// Those of [`History::by`].
    pub fn latest(&self, root: &PublicKey) -> Result<Vec<Write<'a, E>>, ProdromeError> {
        let Some(proof) = self.objects.held.proof().under(root) else {
            return Ok(Vec::new());
        };
        let policy = Under(proof);
        let state = fold(&self.dag.nodes()?);
        let mut read_now = BTreeSet::new();
        for (_, writes) in state.entities() {
            let registers = read(writes, None, &policy);
            for register in E::registers(&self.objects.vocabulary) {
                read_now.extend(registers.reading(register).iter().map(|write| write.name));
            }
        }
        let mut writes = self.by(root)?;
        writes.retain(|write| read_now.contains(&write.name));
        Ok(writes)
    }
}

/// A write of the person: its name, its instant in ms since 1970, and what it says.
pub(crate) struct Written<'a, E> {
    pub(crate) name: Hash,
    pub(crate) ms: u64,
    pub(crate) event: &'a E,
}

/// The writes in `held` that are the person's own, in the order they were made in. Each comes after the writes it was
/// made over, and two that neither was made over come in the order of their instants: a second try does not rest on the
/// write that was refused, and a phone and a laptop that were apart did not see each other's.
fn made<E: Schema>(
    held: &Dag<E>,
    own: impl Fn(&Hash, &E) -> bool,
) -> Result<Vec<Written<'_, E>>, String> {
    // The latest instant of a write of the person at or under each object.
    let mut latest: BTreeMap<Hash, u64> = BTreeMap::new();
    let mut written = Vec::new();
    for name in held.linearise().map_err(|e| e.to_string())? {
        let object = held.get(name);
        let parents = object.map(parents_of).unwrap_or_default();
        let under = parents.iter().filter_map(|name| latest.get(name));
        let under = under.max().copied().unwrap_or(0);
        let event = object.and_then(Envelope::event);
        let event = event.filter(|event| own(name, event));
        let ms = event.map_or(under, |event| under.max(milliseconds(event.at())));
        latest.insert(*name, ms);
        written.extend(event.map(|event| Written {
            name: *name,
            ms,
            event,
        }));
    }
    written.sort_by_key(|write| write.ms);
    Ok(written)
}

/// The instant of a write that is made at `ms`. A store names an event by what it says, so two taps that say the same
/// thing in the same instant would be one event: each is a millisecond after the last of `written`, at the least.
fn after<E>(written: &[Written<'_, E>], ms: u64) -> Result<Datetime, String> {
    let ms = written.last().map_or(ms, |last| ms.max(last.ms + 1));
    let ms = i64::try_from(ms).map_err(|e| e.to_string())?;
    let when = DateTime::from_timestamp_millis(ms)
        .ok_or("the clock is past the calendar")?
        .naive_utc();
    prodrome::fpl::datetime_of(when).map_err(|e| e.to_string())
}

/// The ms since 1970 at `at`, and zero for an instant before it.
fn milliseconds(at: Datetime) -> u64 {
    let ms = prodrome::fpl::instant_of(at).and_utc().timestamp_millis();
    u64::try_from(ms).unwrap_or(0)
}
