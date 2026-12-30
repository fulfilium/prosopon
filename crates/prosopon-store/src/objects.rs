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
use viewtree::replica::End;
use viewtree::state::Wait;

use crate::covers::refusals;
use crate::proof::{Proven, Proves, Session, Signed, Writer};
use crate::shelf::Recorded;
use crate::waits::{Held, Stage, Waits};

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
    /// `held` without the refused objects, without the writes that the person took back, and without what rests on
    /// either.
    history: Dag<E>,
    /// The greatest of the words that each object was refused in: the order of the refusals does not matter.
    refused: BTreeMap<Hash, String>,
    /// The objects held that this person says and that their key has not signed. They count here at once, and no other
    /// holder hears of them.
    unsigned: BTreeSet<Hash>,
    /// The writes of other actors that the device gave and that nobody has signed here yet. No other holder hears of
    /// them, because it would drop them.
    unproved: BTreeSet<Hash>,
    /// Objects that came in and have no print, see [`Self::printed`].
    unprinted: BTreeSet<Hash>,
    waits: Waits,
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
            unproved: self.unproved.clone(),
            unprinted: self.unprinted.clone(),
            waits: self.waits.clone(),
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
            unproved: BTreeSet::new(),
            unprinted: BTreeSet::new(),
            waits: Waits::default(),
        }
    }

    pub(crate) fn writer(&self) -> &Writer<P::Key> {
        &self.writer
    }

    pub(crate) fn vocabulary(&self) -> &E::Vocabulary {
        &self.vocabulary
    }

    pub(crate) fn genesis(&self) -> &Hash {
        &self.genesis
    }

    /// The names of the objects held, in the order in which they came.
    pub(crate) fn came(&self) -> &[Hash] {
        self.held.came()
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

    /// The history as another holder may hear of it: without what waits, what nobody has signed yet and what has no
    /// print, and without what rests on any of these.
    pub(crate) fn offered(&self) -> Cow<'_, Dag<E>> {
        let mut names: BTreeSet<Hash> = self.unsigned.union(&self.unproved).copied().collect();
        if !names.is_empty() {
            // Another key may have signed the object that says whose this key is.
            for signed in self.held().held().filter_map(|(_, object)| signs(object)) {
                names.remove(&signed);
            }
        }
        names.extend(self.waits.waiting());
        names.extend(&self.unprinted);
        without(&self.history, names)
    }

    /// The history without what waits, and without what rests on that.
    pub(crate) fn open(&self) -> Cow<'_, Dag<E>> {
        without(&self.history, self.waits.waiting())
    }

    /// `part`, some of the objects held, without what was refused and what rests on it.
    pub(crate) fn taken<'a>(&self, part: &'a Dag<E>) -> Cow<'a, Dag<E>> {
        let refused = self.refused.keys().filter(|name| part.holds(name));
        without(part, refused.copied().collect())
    }

    pub(crate) fn waits(&self) -> &Waits {
        &self.waits
    }

    /// Changes what waits, and brings the history up to that.
    pub(crate) fn wait(&mut self, change: impl FnOnce(&mut Waits)) {
        let before = self.waits.back();
        change(&mut self.waits);
        if self.waits.back() != before {
            self.rebuild();
        }
    }

    /// What this person's key is to sign: nothing that can still be taken back.
    pub(crate) fn unsigned(&self) -> Vec<Unsigned> {
        let names = self.to_sign().into_iter();
        names
            .filter_map(|name| P::unsigned(&self.writer.key, &name))
            .collect()
    }

    fn to_sign(&self) -> Vec<Hash> {
        let open = self.open();
        let names = self.unsigned.iter().copied();
        names.filter(|name| open.get(name).is_some()).collect()
    }

    /// Signs what this person says, in a program that has the secret itself.
    pub(crate) fn sign(&mut self, secret: &P::Secret) {
        for name in self.to_sign() {
            if let Some(signature) = P::signature(secret, &name) {
                self.hold(signature);
            }
        }
    }

    /// Whether what is held proves that the write `name` is its actor's.
    pub(crate) fn proves(&self, name: &Hash) -> bool {
        self.held.proves(&self.writer.key, name)
    }

    /// Whether a fold of this person reads the write `name`: it is proven, or their own key has still to sign it.
    pub(crate) fn counts(&self, name: &Hash) -> bool {
        self.unsigned.contains(name) || self.proves(name)
    }

    pub(crate) fn wrote(&self, name: &Hash, event: &E) -> bool {
        *event.actor() == self.writer.actor && self.counts(name)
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
        let lacks = said
            .iter()
            .filter(|(name, object)| P::needs(*object) && !signed.contains(name));
        let (lacks, others): (Vec<_>, Vec<_>) =
            lacks.partition(|(_, object)| object.event().is_none_or(mine));
        self.unproved
            .extend(others.into_iter().map(|(name, _)| *name));
        let lacks: Vec<Hash> = lacks.into_iter().map(|(name, _)| *name).collect();
        let writes = said.values().filter_map(Envelope::event).any(mine);
        self.unsigned.extend(lacks);
        if writes && let Some(object) = P::introduces(self) {
            let name = self.hold(object);
            // Its signature can have come before it.
            if P::introduces(self).is_some() {
                self.unsigned.insert(name);
            }
        }
    }

    /// Those of `arrived` that need a signature and have one, beside them or here.
    fn signed(&self, arrived: &BTreeMap<Hash, Envelope<E>>) -> BTreeSet<Hash> {
        let beside: BTreeSet<Hash> = arrived.values().filter_map(signs).collect();
        let needs = arrived.iter().filter(|(_, object)| P::needs(object));
        let (mut has, lacks): (BTreeSet<Hash>, BTreeSet<Hash>) = needs
            .map(|(name, _)| *name)
            .partition(|name| beside.contains(name));
        if !lacks.is_empty() {
            let here = self.held().held().filter_map(|(_, object)| signs(object));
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
            if let Some(name) = signs(object) {
                self.unproved.remove(&name);
            }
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
    ) -> BTreeSet<Hash> {
        let mut arrived = self.new_of(texts);
        let signed = self.signed(&arrived);
        arrived.retain(|name, object| !P::needs(object) || signed.contains(name));
        let came = arrived.keys().copied().collect();
        self.join(arrived, refused);
        came
    }

    /// Joins `texts` from where only this person writes, and the words that holders refused objects in. Of what has no
    /// signature, only the writes are surely this person's: somebody else can have said whose a key is. A write of
    /// another actor can arrive before its signature.
    pub(crate) fn restore(
        &mut self,
        texts: impl IntoIterator<Item = impl Into<Vec<u8>>>,
        refused: BTreeMap<Hash, String>,
    ) -> BTreeSet<Hash> {
        let arrived = self.new_of(texts);
        let came = arrived.keys().copied().collect();
        self.restores(arrived, refused);
        came
    }

    /// As [`Self::restore`], of `texts` that are all there is. So nobody will ever sign a write of another actor that
    /// nobody signed in them, and it is dropped.
    pub(crate) fn restore_whole(
        &mut self,
        texts: impl IntoIterator<Item = impl Into<Vec<u8>>>,
        refused: BTreeMap<Hash, String>,
    ) {
        let mut arrived = self.new_of(texts);
        let signed = self.signed(&arrived);
        arrived.retain(|name, object| {
            let mine = |event: &E| *event.actor() == self.writer.actor;
            !P::needs(object) || signed.contains(name) || object.event().is_none_or(mine)
        });
        self.restores(arrived, refused);
    }

    /// Notes which of `came`, objects that just came in, have no print: a schema's reader that keeps less than a
    /// print holds makes none (prodrome law 209). A letter sends prints, so [`Self::offered`] leaves these out. A husk,
    /// held by its name alone, is not one of them.
    ///
    /// # Errors
    /// One of `came` has no print.
    pub(crate) fn printed(&mut self, came: &BTreeSet<Hash>) -> Result<(), String> {
        let held = self.held.dag();
        let unprinted = came
            .iter()
            .filter(|name| held.get(name).is_some() && held.print(name).is_none());
        let unprinted: Vec<Hash> = unprinted.copied().collect();
        self.unprinted.extend(&unprinted);
        match unprinted.first() {
            Some(name) => Err(format!("object {name} has no print to send")),
            None => Ok(()),
        }
    }

    fn restores(
        &mut self,
        mut arrived: BTreeMap<Hash, Envelope<E>>,
        refused: BTreeMap<Hash, String>,
    ) {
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
            self.rebuild();
        }
    }

    fn rebuild(&mut self) {
        let back = self.waits.back();
        let held = self.held().held();
        self.history = held
            .filter(|(name, _)| !back.contains(name))
            .map(|(name, object)| (*name, object.clone()))
            .collect();
        self.history.refuse(self.refused.clone());
        self.history = self.history.interior();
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
        let name = self.made::<R>(event, at, saw)?;
        P::covers(self).map_err(|e| e.to_string())?;
        Ok(name)
    }

    /// As [`Self::seal`] for each of `events`, and they wait under the mark that `mark` makes of their names. After an
    /// error those that were written are as good as taken back.
    pub(crate) fn seal_held<R: Recorded<Kind = E>>(
        &mut self,
        events: &[R::Event],
        at: u64,
        saw: &BTreeSet<Hash>,
        wait: &Wait,
        mark: impl FnOnce(&BTreeSet<Hash>) -> Hash,
    ) -> Result<Hash, String> {
        let mut writes = BTreeSet::new();
        let made = events.iter().try_for_each(|event| {
            writes.insert(self.made::<R>(event, at, saw.iter().copied())?);
            Ok(())
        });
        let mark = mark(&writes);
        let stage = match &made {
            Ok(()) => Stage::Open,
            Err::<(), String>(_) => Stage::Ended(End::Back),
        };
        let wait = wait.clone();
        self.wait(|waits| {
            let held = Held {
                wait,
                writes,
                stage,
            };
            waits.begin(mark, held);
        });
        made?;
        P::covers(self).map_err(|e| e.to_string())?;
        Ok(mark)
    }

    fn made<R: Recorded<Kind = E>>(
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
        Ok(self.say(Envelope::Change(mk_change(self.genesis, deps, event)?)))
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
}

impl<'a, E: Schema> History<'a, E, Session> {
    /// The events. A write comes after those that it rests on.
    ///
    /// # Errors
    /// An object rests on itself.
    pub fn events(&self) -> Result<impl Iterator<Item = &'a E> + use<'a, E>, String> {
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

/// What `object` is a signature of, if it is one.
fn signs<E: Schema>(object: &Envelope<E>) -> Option<Hash> {
    match object {
        Envelope::Signed(signed) => Some(signed.object),
        Envelope::Genesis(_)
        | Envelope::Sealed { .. }
        | Envelope::Woven { .. }
        | Envelope::Change(_)
        | Envelope::Snapshot(_)
        | Envelope::KeyAdded(_)
        | Envelope::KeyRevoked(_) => None,
    }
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

/// `dag` without `names` and what rests on them.
fn without<E: Schema>(dag: &Dag<E>, names: BTreeSet<Hash>) -> Cow<'_, Dag<E>> {
    if names.is_empty() {
        return Cow::Borrowed(dag);
    }
    let mut rest = dag.clone();
    let names = names.into_iter().map(|name| (name, String::new()));
    rest.refuse(names.collect());
    Cow::Owned(rest.interior())
}
