//! The objects that a program holds of one store, those that were refused among them, and the history that is left. A
//! [`Shelf`](crate::shelf::Shelf) and an [`Office`](crate::office::Office) each hold one.

use std::borrow::Cow;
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
use prosopon::kept::Unsigned;

use crate::covers::refusals;
use crate::proof::{Proven, Proves, Signed, Writer};
use crate::shelf::Recorded;

/// What one program holds of the store that `genesis` begins. An object is named by its bytes and taking is union, so
/// two that have heard the same hold the same, in any order of arrival.
pub struct Objects<E: Schema, P: Proves> {
    vocabulary: E::Vocabulary,
    genesis: Hash,
    writer: Writer<P::Key>,
    /// The part of no objects. Each part starts as a copy of it, so all of them share the signatures checked.
    none: Proven<E, P>,
    /// Every object, the refused ones too.
    held: Proven<E, P>,
    /// `held` without the refused objects and what rests on them.
    history: Dag<E>,
    /// The greatest of the words that each object was refused in: the order of the refusals does not matter.
    refused: BTreeMap<Hash, String>,
    /// The objects held that this person says and that their key has not signed. They count here at once, and no other
    /// holder hears of them.
    unsigned: BTreeSet<Hash>,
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
            unsigned: self.unsigned.clone(),
        }
    }
}

impl<E: Schema, P: Proves> Objects<E, P> {
    pub(crate) fn new(vocabulary: E::Vocabulary, writer: Writer<P::Key>, genesis: Hash) -> Self {
        let none = Proven::new(&writer.key);
        Self {
            vocabulary,
            genesis,
            held: none.clone(),
            none,
            writer,
            history: Dag::from_iter([]),
            refused: BTreeMap::new(),
            unsigned: BTreeSet::new(),
        }
    }

    pub(crate) fn writer(&self) -> &Writer<P::Key> {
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

    pub(crate) fn proof(&self) -> &P::Proof {
        self.held.proof()
    }

    pub(crate) fn history(&self) -> &Dag<E> {
        &self.history
    }

    /// The history as another holder may hear of it: without what this person's key has not signed yet, and without what
    /// rests on that.
    pub(crate) fn offered(&self) -> Cow<'_, Dag<E>> {
        if self.unsigned.is_empty() {
            return Cow::Borrowed(&self.history);
        }
        let mut offered = self.history.clone();
        let unsigned = self.unsigned.iter();
        offered.refuse(unsigned.map(|name| (*name, String::new())).collect());
        Cow::Owned(offered.interior())
    }

    /// What this person's key is to sign.
    pub(crate) fn unsigned(&self) -> impl Iterator<Item = Unsigned> {
        let names = self.unsigned.iter();
        names.filter_map(|name| P::unsigned(&self.writer.key, name))
    }

    /// Signs what this person says, in a program that has the secret itself.
    pub(crate) fn sign(&mut self, secret: &P::Secret) {
        for name in self.unsigned.clone() {
            if let Some(signature) = P::signature(secret, &name) {
                self.hold(signature);
            }
        }
    }

    /// Whether what is held proves that the write `name` is its actor's.
    pub(crate) fn proves(&self, name: &Hash) -> bool {
        self.held.proves(&self.writer.key, name)
    }

    pub(crate) fn wrote(&self, name: &Hash, event: &E) -> bool {
        *event.actor() == self.writer.actor && (self.unsigned.contains(name) || self.proves(name))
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

    /// Holds what this person says.
    pub(crate) fn say(&mut self, object: Envelope<E>) -> Hash {
        let name = seal_hash(&object);
        self.believe(&[(name, object)].into());
        name
    }

    /// Holds what this person says, by themselves or from where only they write.
    pub(crate) fn believe(&mut self, said: &BTreeMap<Hash, Envelope<E>>) {
        self.grow(said.clone());
        self.says(said);
    }

    /// Of `said`, what this person's key has not signed is to be signed. A write is said by its actor and by nobody else.
    /// With a write of this person, what says whose their key is is held and is to be signed too, unless it is signed.
    fn says(&mut self, said: &BTreeMap<Hash, Envelope<E>>) {
        let signed = self.signed(said);
        let mine = |event: &E| *event.actor() == self.writer.actor;
        let lacks = said.iter().filter(|(name, object)| {
            P::needs(object) && !signed.contains(name) && object.event().is_none_or(mine)
        });
        let lacks: Vec<Hash> = lacks.map(|(name, _)| *name).collect();
        let writes = said.values().filter_map(Envelope::event).any(mine);
        self.unsigned.extend(lacks);
        if writes && let Some(object) = P::introduces(self) {
            let name = self.hold(object);
            self.unsigned.insert(name);
        }
    }

    /// Those of `arrived` that need a signature and have one, beside them or here.
    fn signed(&self, arrived: &BTreeMap<Hash, Envelope<E>>) -> BTreeSet<Hash> {
        let signed = |object: &Envelope<E>| match object {
            Envelope::Signed(signed) => Some(signed.object),
            _ => None,
        };
        let beside: BTreeSet<Hash> = arrived.values().filter_map(signed).collect();
        let needs = arrived.iter().filter(|(_, object)| P::needs(object));
        let (mut has, lacks): (BTreeSet<Hash>, BTreeSet<Hash>) = needs
            .map(|(name, _)| *name)
            .partition(|name| beside.contains(name));
        if !lacks.is_empty() {
            let here = self.held().held().filter_map(|(_, object)| signed(object));
            has.extend(here.filter(|name| lacks.contains(name)));
        }
        has
    }

    /// Holds what somebody says.
    pub(crate) fn hold(&mut self, object: Envelope<E>) -> Hash {
        let name = seal_hash(&object);
        self.grow([(name, object)].into());
        name
    }

    fn grow(&mut self, arrived: BTreeMap<Hash, Envelope<E>>) {
        self.history.grow(arrived.clone());
        self.hear(arrived);
    }

    fn hear(&mut self, arrived: BTreeMap<Hash, Envelope<E>>) {
        for object in arrived.values() {
            if let Some(name) = P::signs(&self.writer.key, &self.unsigned, object) {
                self.unsigned.remove(&name);
            }
        }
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

    /// Those of `texts` that are new here, each under the name that it has once it is read. A text that is no object, or
    /// one of another store, is dropped alone.
    fn new_of(
        &self,
        texts: impl IntoIterator<Item = impl Into<Vec<u8>>>,
    ) -> BTreeMap<Hash, Envelope<E>> {
        let texts = Dag::from_texts(&self.vocabulary, texts);
        let new = texts
            .held()
            .filter(|(name, object)| !self.held().holds(name) && self.is_of_it(name, object));
        new.map(|(name, object)| (*name, object.clone())).collect()
    }

    /// Joins `texts` that another holder brought, and the words that it refused objects in. An object that nobody has
    /// signed is dropped alone: kept on the device, it would come back as one that this person says.
    pub(crate) fn take(
        &mut self,
        texts: impl IntoIterator<Item = impl Into<Vec<u8>>>,
        refused: BTreeMap<Hash, String>,
    ) {
        let mut arrived = self.new_of(texts);
        let signed = self.signed(&arrived);
        arrived.retain(|name, object| !P::needs(object) || signed.contains(name));
        self.join(arrived, refused);
    }

    /// Joins `texts` from where only this person writes, and the words that holders refused objects in. Of what has no
    /// signature, only the writes are surely this person's: somebody else can have said whose a key is.
    pub(crate) fn restore(
        &mut self,
        texts: impl IntoIterator<Item = impl Into<Vec<u8>>>,
        refused: BTreeMap<Hash, String>,
    ) {
        let mut arrived = self.new_of(texts);
        self.join(arrived.clone(), refused);
        arrived.retain(|_, object| object.event().is_some());
        self.says(&arrived);
    }

    fn join(&mut self, arrived: BTreeMap<Hash, Envelope<E>>, refused: BTreeMap<Hash, String>) {
        let before = self.refused.clone();
        for (name, words) in refused {
            let held = self.refused.entry(name).or_default();
            *held = words.max(std::mem::take(held));
        }
        if self.refused == before && !arrived.keys().any(|name| before.contains_key(name)) {
            self.grow(arrived);
        } else {
            self.hear(arrived);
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
        let change = self.say(Envelope::Change(mk_change(self.genesis, deps, event)?));
        P::covers(self)?;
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

/// What a root proves. Each binds, and no other object.
struct Under<'p> {
    proof: &'p Proof,
    /// What the writer says and has not signed, under the writer's own root.
    unsigned: Option<&'p BTreeSet<Hash>>,
}

impl Under<'_> {
    fn proves(&self, name: &Hash) -> bool {
        self.proof.proves(name) || self.unsigned.is_some_and(|names| names.contains(name))
    }
}

impl<E: Schema> Policy<E> for Under<'_> {
    fn standing(&self, object: &Hash, _: &E) -> Bound {
        if self.proves(object) {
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

    fn under(&self, root: &PublicKey) -> Option<Under<'a>> {
        let proof = self.objects.held.proof().under(root)?;
        let unsigned = (root == self.root()).then_some(&self.objects.unsigned);
        Some(Under { proof, unsigned })
    }

    /// The events that `root` proves. Under the writer's own root these are also the ones that the writer's device has not
    /// signed yet. A write comes after those that it rests on. One root at a time: with two in one
    /// list, each could speak for the other. A key that is not one of the roots of the shelf proves none.
    ///
    /// # Errors
    /// None on objects that were read from their texts: no object rests on itself.
    pub fn by(&self, root: &PublicKey) -> Result<Vec<Write<'a, E>>, ProdromeError> {
        let Some(under) = self.under(root) else {
            return Ok(Vec::new());
        };
        let proved = self
            .dag
            .linearise()?
            .iter()
            .filter(|name| under.proves(name));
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
        let Some(under) = self.under(root) else {
            return Ok(Vec::new());
        };
        let state = fold(&self.dag.nodes()?);
        let mut read_now = BTreeSet::new();
        for (_, writes) in state.entities() {
            let registers = read(writes, None, &under);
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
