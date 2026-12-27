//! One set of objects whose writers sign them, and who else has which of them: the device, or another person's program.
//! [`shelf::Shelf`](crate::shelf::Shelf) is the store of a page that a server judges; here nobody judges, and a write
//! counts where a key that the reader trusts proves it. Both are a [`Store`], so a page is written in the same way over
//! either.

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use prodrome::change::mk_change;
use prodrome::dag::Dag;
use prodrome::event::{Actor, Envelope, Hash, parse_event, seal_hash};
use prodrome::exchange::{Letter, Peer, Place, Report, SignedReport};
use prodrome::fold::{Product, read};
use prodrome::genesis::Genesis;
use prodrome::literal::ProdromeError;
use prodrome::policy::{Policy, Standing as Bound};
use prodrome::registers::{deps_for, fold};
use prodrome::schema::Schema;
use prodrome::sign::{Checks, KeyAdded, Proof, PublicKey, Registrar, Secret};
use prodrome::snapshot::{Attestation, attest};
use prosopon::kept::{Line, Root, Thing};
use viewtree::Whose;
use viewtree::replica::{Heads, Joined, Own, Store};
use viewtree::state::{Holder, Kept, ObjectKey, Said, Standing};

use crate::run::Run;
use crate::shelf::{Recorded, Written, after, hashes, made, named};

/// How many checked signatures a shelf remembers.
const CHECKS: usize = 1 << 16;

/// How many tips a shelf writes over. A report has a name of 64 characters for each tip, and the signature of a change
/// that was replaced stays a tip, because no change may rest on it.
const TIPS: usize = 32;

/// An event that a trusted key proves.
#[derive(Debug)]
pub struct Write<'a, E> {
    pub name: Hash,
    pub event: &'a E,
}

/// The person who writes, and how this program speaks for them.
#[derive(Clone)]
pub struct Writer {
    pub run: Run,
    pub actor: Actor,
    /// It signs the writes and the reports, so the two have one signer.
    pub secret: Secret,
    /// The key that proves that `secret` is the actor's.
    pub root: PublicKey,
    /// The wall clock, in ms since 1970, when the page's clock read zero.
    pub epoch: u64,
    /// The most bytes of objects in one letter to another person. A letter has one object at the least.
    pub letter: usize,
}

/// Another person's program, as a holder of the store.
#[must_use]
pub fn person(key: &PublicKey) -> Holder {
    Holder::Other(key.as_str().to_owned())
}

/// What a device keeps for a shelf is a set of texts. An object is its print, and `has` begins the names that another
/// program has reported: no print begins with it, because a print is a constructor and its fields.
const HAS: &str = "has ";

fn has(key: &PublicKey, names: &BTreeSet<Hash>) -> Thing {
    let names = names.iter().copied().map(Hash::to_hex);
    let words: Vec<String> = [key.as_str().to_owned()].into_iter().chain(names).collect();
    format!("{HAS}{}", words.join(" ")).into()
}

fn reported(thing: &Thing) -> Option<(PublicKey, BTreeSet<Hash>)> {
    let mut words = thing.text().ok()?.strip_prefix(HAS)?.split(' ');
    let key = PublicKey::new(words.next()?).ok()?;
    let names = words.map(Hash::new).collect::<Result<_, _>>().ok()?;
    Some((key, names))
}

/// Some or all of the objects of a shelf, with their proof under each root that the shelf reads under. Each proof is
/// the proof of `dag` as it now is: `dag` changes only through [`Part::grow`].
#[derive(Clone)]
struct Part<E> {
    dag: Dag<E>,
    proofs: BTreeMap<PublicKey, Proof>,
}

fn under(root: &PublicKey) -> Registrar {
    Registrar::Roots([root.clone()].into())
}

impl<E: Schema> Part<E> {
    fn new(roots: &BTreeSet<PublicKey>) -> Self {
        let dag = Dag::from_iter([]);
        let proofs = roots
            .iter()
            .map(|root| (root.clone(), Proof::of(&dag, &under(root))));
        Part {
            proofs: proofs.collect(),
            dag,
        }
    }

    /// Adds `arrived`, and continues each proof over what it took.
    fn grow(&mut self, arrived: BTreeMap<Hash, Envelope<E>>, checks: &Checks) {
        let taken = self.dag.grow(arrived);
        for proof in self.proofs.values_mut() {
            proof.grow(&self.dag, &taken, checks);
        }
    }

    /// Adds those of `held` that `names` has and this part lacks. One whose parents are not among them waits, and
    /// proves nothing yet.
    fn follow<'n>(
        &mut self,
        held: &Dag<E>,
        names: impl IntoIterator<Item = &'n Hash>,
        checks: &Checks,
    ) {
        let new = names.into_iter().filter(|name| !self.dag.holds(name));
        let new = new.filter_map(|name| Some((*name, held.get(name)?.clone())));
        let new = new.collect();
        self.grow(new, checks);
    }

    fn proves(&self, root: &PublicKey, name: &Hash) -> bool {
        self.proofs
            .get(root)
            .is_some_and(|proof| proof.proves(name))
    }
}

/// What this program and another one have told each other.
#[derive(Clone)]
struct Exchange {
    peer: Peer,
    carried: Carried,
    /// The number of this program's last letter when the other one last began.
    after: u64,
}

/// What the line has carried to the other program, which it may not have heard yet.
#[derive(Clone)]
enum Carried {
    /// Nothing since the line opened, so the next letter begins, and its reader counts nothing
    /// that it sent before as told.
    Nothing,
    Since {
        /// The names in the reports.
        told: BTreeSet<Hash>,
        /// The objects.
        sent: BTreeSet<Hash>,
    },
}

impl Exchange {
    fn new(run: Hash, carried: Carried) -> Self {
        Self {
            peer: Peer::new(run, []),
            carried,
            after: 0,
        }
    }

    fn hear(&mut self, report: Report) {
        let now = self.peer.pass().at;
        match (&report, &self.carried) {
            // Its writer can have lost what was on its way.
            (Report::Begin { .. }, Carried::Since { .. }) => {
                self.carried = Carried::again();
                self.after = now;
            }
            (Report::Begin { .. }, Carried::Nothing) => self.after = now,
            (Report::Answer { .. }, _) => {}
        }
        self.peer.hear(report);
    }

    /// What the other program lacks and what it was not told, less what the line has carried: none when that is nothing.
    /// Each letter that is carried says a new name or brings a new object, so an exchange ends.
    fn letter<E: Schema>(
        &self,
        held: &Dag<E>,
        limit: usize,
    ) -> Result<Option<Letter>, ProdromeError> {
        let mut peer = self.peer.clone();
        let mut whole = peer.begin(held, |name| Some(by_name(name)), usize::MAX)?;
        let Carried::Since { told, sent } = &self.carried else {
            return carry(held, whole, limit).map(Some);
        };
        whole
            .prints
            .retain(|name| Hash::new(name.as_str()).is_ok_and(|name| !sent.contains(&name)));
        let (Report::Begin { both, more, .. } | Report::Answer { both, more, .. }) = &whole.report;
        if whole.prints.is_empty() && both.union(more).all(|name| told.contains(name)) {
            return Ok(None);
        }
        whole.report = follows(whole.report);
        carry(held, whole, limit).map(Some)
    }

    fn carried(&mut self, report: Report, prints: &[String]) {
        if let Carried::Nothing = self.carried {
            self.carried = Carried::again();
        }
        if report.place().at <= self.after {
            return;
        }
        let (Report::Begin { both, more, .. } | Report::Answer { both, more, .. }) = report;
        if let Carried::Since { told, sent } = &mut self.carried {
            told.extend(both);
            told.extend(more);
            sent.extend(prints.iter().map(|print| Hash::of_bytes(print.as_bytes())));
        }
    }
}

impl Carried {
    fn again() -> Self {
        Self::Since {
            told: BTreeSet::new(),
            sent: BTreeSet::new(),
        }
    }
}

/// `report` for a letter that follows one that was carried. Its reader keeps what it counts as told. It answers one run
/// that was heard: a run that it does not answer is told more than it needs, and never less. While no run was heard
/// there is nothing to answer, and it begins.
fn follows(report: Report) -> Report {
    match report {
        Report::Begin {
            place,
            heard,
            both,
            more,
        } => match heard.first_key_value() {
            Some((&run, &at)) => Report::Answer {
                place,
                heard: Place { run, at },
                both,
                more,
            },
            None => Report::Begin {
                place,
                heard,
                both,
                more,
            },
        },
        answer @ Report::Answer { .. } => answer,
    }
}

/// Another program whose reports are believed.
#[derive(Clone)]
struct Other<E> {
    exchange: Exchange,
    /// The names of the peer that the device has.
    kept: BTreeSet<Hash>,
    /// The objects of the store that it has: those that the peer has reached.
    part: Part<E>,
}

/// A program that is answered and not believed: another device of a person says so what it is.
#[derive(Clone)]
struct Stranger {
    /// Whose line its letters come by, and the answers go by.
    by: Holder,
    exchange: Exchange,
}

/// The print of an object while a letter is being made: its name, because the letter is asked for whole, and `carry`
/// chooses what goes.
fn by_name(name: &Hash) -> Vec<u8> {
    name.to_hex().into_bytes()
}

/// What `name` is about: the object that it signs, or itself.
fn object<'a, E: Schema>(held: &'a Dag<E>, name: &'a Hash) -> &'a Hash {
    match held.get(name) {
        Some(Envelope::Signed(signed)) => &signed.object,
        _ => name,
    }
}

/// The letter that has names for prints, with the prints of those names up to `limit` bytes in total, and one at least.
/// The keys go first and a signature goes next to its object, so whoever reads this letter can use each change that it
/// brings.
///
/// The report also states the tips of what goes, as it does when [`Peer::begin`] cuts a letter itself. The reader
/// reports them back, and so this program learns that they arrived, also where the reader's own tips are unknown here.
fn carry<E: Schema>(held: &Dag<E>, letter: Letter, limit: usize) -> Result<Letter, ProdromeError> {
    let names: Vec<Hash> = letter.prints.iter().flat_map(Hash::new).collect();
    let place: BTreeMap<&Hash, usize> = names.iter().zip(0..).collect();
    let mut order: Vec<&Hash> = names.iter().collect();
    // The names come parents first, and the sort is stable: a signature stays after its object. The object of one whose
    // object went before has no place, and comes first. No change rests on the key that proves it.
    order.sort_by_key(|name| {
        let object = object(held, name);
        let begins = matches!(
            held.get(object),
            Some(Envelope::Genesis(_) | Envelope::KeyAdded(_))
        );
        (!begins, place.get(object))
    });
    let prints = order.into_iter().filter_map(|name| {
        let print = held.print(name)?;
        Some((name, String::from_utf8(print).ok()?))
    });
    let mut bytes = 0;
    let fits = prints.enumerate().take_while(|(n, (_, print))| {
        bytes += print.len();
        *n == 0 || bytes <= limit
    });
    let (sent, prints): (Vec<&Hash>, Vec<String>) = fits.map(|(_, carried)| carried).unzip();
    let mut carried = held.reach()?;
    carried.close(sent);
    let mut report = letter.report;
    let (Report::Begin { both, more, .. } | Report::Answer { both, more, .. }) = &mut report;
    more.extend(carried.tips().difference(both).copied());
    Ok(Letter { prints, report })
}

/// Adds `keys`, signed by `root`.
///
/// Each key is one addition to the store that `genesis` begins, with the root's signature of it.
#[must_use]
pub fn added<E: Schema>(
    genesis: &Genesis,
    root: &Secret,
    keys: &[(Actor, PublicKey)],
) -> Vec<Envelope<E>> {
    let genesis = seal_hash(&Envelope::<E>::Genesis(genesis.clone()));
    let signed = keys.iter().flat_map(|(actor, key)| {
        let added = Envelope::KeyAdded(KeyAdded {
            genesis,
            actor: actor.clone(),
            key: key.clone(),
        });
        let signature = Envelope::Signed(root.sign(&seal_hash(&added)));
        [added, signature]
    });
    signed.collect()
}

/// A store whose writers sign. It is the store that one genesis begins, as the holder of one key has it.
pub struct Shelf<R: Recorded> {
    vocabulary: <R::Kind as Schema>::Vocabulary,
    genesis: Hash,
    writer: Writer,
    /// How many strangers this run has met.
    met: u64,
    held: Part<R::Kind>,
    /// The programs whose reports are believed, by the keys that sign them.
    others: BTreeMap<PublicKey, Other<R::Kind>>,
    strangers: BTreeMap<PublicKey, Stranger>,
    /// The names of the objects that the device has.
    kept: BTreeSet<Hash>,
    /// The objects of `held` that `kept` names.
    device: Part<R::Kind>,
    checks: Rc<Checks>,
}

// By hand: a derive would ask the marker `R` itself to be `Clone`.
impl<R: Recorded> Clone for Shelf<R> {
    fn clone(&self) -> Self {
        Self {
            vocabulary: self.vocabulary.clone(),
            genesis: self.genesis,
            writer: self.writer.clone(),
            met: self.met,
            held: self.held.clone(),
            others: self.others.clone(),
            strangers: self.strangers.clone(),
            kept: self.kept.clone(),
            device: self.device.clone(),
            checks: Rc::clone(&self.checks),
        }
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

impl<R: Recorded> Shelf<R> {
    /// The store that `genesis` begins, as `writer` has it. `first` has the objects that every program of this person
    /// makes again. `roots` are the other keys that the shelf trusts to say whose a key is: it reads under each of them
    /// and under the writer's. `others` are the keys whose reports are believed.
    pub fn new(
        vocabulary: <R::Kind as Schema>::Vocabulary,
        writer: Writer,
        genesis: Genesis,
        first: impl IntoIterator<Item = Envelope<R::Kind>>,
        roots: impl IntoIterator<Item = PublicKey>,
        others: impl IntoIterator<Item = PublicKey>,
    ) -> Self {
        let genesis = Envelope::Genesis(genesis);
        let roots: BTreeSet<PublicKey> = roots.into_iter().chain([writer.root.clone()]).collect();
        let run = writer.run;
        let unheard = || Other {
            exchange: Exchange::new(run.name(), Carried::Nothing),
            kept: BTreeSet::new(),
            part: Part::new(&roots),
        };
        let mut shelf = Self {
            vocabulary,
            genesis: seal_hash(&genesis),
            writer,
            met: 0,
            held: Part::new(&roots),
            others: others.into_iter().map(|key| (key, unheard())).collect(),
            strangers: BTreeMap::new(),
            kept: BTreeSet::new(),
            device: Part::new(&roots),
            checks: Rc::new(Checks::new(CHECKS)),
        };
        let first = [genesis].into_iter().chain(first);
        let first = first.map(|object| (seal_hash(&object), object)).collect();
        shelf.held.grow(first, &shelf.checks);
        shelf.follow();
        shelf
    }

    /// This program, as a holder of another person's store.
    fn me(&self) -> Holder {
        person(&self.writer.secret.public())
    }

    #[must_use]
    pub fn held(&self) -> &Dag<R::Kind> {
        &self.held.dag
    }

    /// The writer's own root, under which the shelf reads the person's own writes.
    #[must_use]
    pub fn root(&self) -> &PublicKey {
        &self.writer.root
    }

    /// Every root that the shelf reads under, the writer's too.
    pub fn roots(&self) -> impl Iterator<Item = &PublicKey> {
        self.held.proofs.keys()
    }

    /// Brings each holder's part up to what the holder has. It runs after each change of `held` or of what a
    /// peer has reached; what the device took changes the device's part alone.
    fn follow(&mut self) {
        self.device.follow(&self.held.dag, &self.kept, &self.checks);
        for other in self.others.values_mut() {
            // A history with no order has no reach, and `by` refuses it when it asks for the order.
            if let Ok(reached) = other.exchange.peer.reached(&self.held.dag) {
                other
                    .part
                    .follow(&self.held.dag, reached.iter(), &self.checks);
            }
        }
    }

    fn hold(&mut self, object: Envelope<R::Kind>) -> Hash {
        let name = seal_hash(&object);
        self.held.grow([(name, object)].into(), &self.checks);
        name
    }

    /// Joins `texts`, each under the name that it has once it is read. A text that is no object is dropped alone.
    fn take(&mut self, texts: impl IntoIterator<Item = impl Into<Vec<u8>>>) {
        let arrived = Dag::from_texts(&self.vocabulary, texts);
        self.held.grow(arrived.objects().clone(), &self.checks);
    }

    /// Writes and signs `event`. It stands over the writes that it replaces. Where the store has more than `TIPS` tips
    /// then, a snapshot covers them.
    fn write(&mut self, event: R::Kind) -> Result<Hash, ProdromeError> {
        let store = self.held.dag.key(&self.genesis);
        let deps = deps_for(&fold(&self.held.dag.nodes()?), &store, &event)?;
        let change = self.hold(Envelope::Change(mk_change(self.genesis, deps, event)?));
        let signed = self.writer.secret.sign_whole(&self.held.dag, &change)?;
        self.hold(Envelope::Signed(signed));
        if self.held.dag.tips().len() > TIPS
            && let Attestation::Fresh(snapshot) = attest(&self.held.dag, self.genesis)?
        {
            self.hold(Envelope::Snapshot(snapshot));
        }
        Ok(change)
    }

    /// Another run or another page kept `things` on the device. One that is not of this shelf changes nothing.
    fn brought(&mut self, things: &[Thing]) {
        self.take(things.iter().map(Thing::bytes));
        for (key, names) in things.iter().filter_map(reported) {
            if let Some(other) = self.others.get_mut(&key) {
                other.exchange.peer.extend(names);
            }
        }
        self.keep(things);
    }

    fn keep(&mut self, things: &[Thing]) {
        for thing in things {
            match reported(thing) {
                None => {
                    self.kept.insert(Hash::of_bytes(thing.bytes()));
                }
                Some((key, names)) => {
                    if let Some(other) = self.others.get_mut(&key) {
                        other.kept.extend(names);
                    }
                }
            }
        }
    }

    /// What the device has not reported. These are the texts of the objects, and what each other program reported.
    fn unkept(&self) -> Vec<Root> {
        let names = self.held.dag.objects().keys();
        let texts = names
            .filter(|name| !self.kept.contains(name))
            .filter_map(|name| {
                let print = self.held.dag.print(name)?;
                Some(Root::of(self.whose(name), print.into()))
            });
        let reports = self.others.iter().filter_map(|(key, other)| {
            let new = other.exchange.peer.names() - &other.kept;
            (!new.is_empty()).then(|| Root::of(Whose::Outside, has(key, &new)))
        });
        texts.chain(reports).collect()
    }

    /// The person's are their own writes, and the signatures of those.
    fn whose(&self, name: &Hash) -> Whose {
        let object = object(&self.held.dag, name);
        let event = self.held.dag.get(object).and_then(Envelope::event);
        if event.is_some_and(|event| self.wrote(object, event)) {
            Whose::Person
        } else {
            Whose::Outside
        }
    }

    /// Joins letters that came by the line to `by`. A letter that does not read is dropped alone. A report that is
    /// signed for another reader says nothing.
    fn open(&mut self, by: &Holder, letters: &[Thing]) {
        let reader = self.writer.secret.public();
        for letter in letters.iter().filter_map(letter) {
            self.take(letter.prints);
            if let Ok((key, report)) = letter.report.open(&reader) {
                let exchange = if let Some(other) = self.others.get_mut(&key) {
                    &mut other.exchange
                } else {
                    let stranger = || {
                        self.met += 1;
                        let run = format!("{} {}", self.writer.run.name(), self.met);
                        Stranger {
                            by: by.clone(),
                            exchange: Exchange::new(
                                Hash::of_bytes(run.as_bytes()),
                                Carried::again(),
                            ),
                        }
                    };
                    &mut self.strangers.entry(key).or_insert_with(stranger).exchange
                };
                exchange.hear(report);
            }
        }
    }

    /// A letter that is made from here on is a later one than each before.
    fn pass(&mut self) {
        let others = self.others.values_mut().map(|other| &mut other.exchange);
        let strangers = self.strangers.values_mut();
        for exchange in others.chain(strangers.map(|stranger| &mut stranger.exchange)) {
            exchange.peer.pass();
        }
    }

    /// The programs that are spoken to by the line to `by`.
    fn exchanges(&mut self, by: &Holder) -> impl Iterator<Item = (&PublicKey, &mut Exchange)> {
        let others = self.others.iter_mut();
        let others = others.filter(move |(key, _)| person(key) == *by);
        let strangers = self.strangers.iter_mut();
        let strangers = strangers.filter(move |(_, stranger)| stranger.by == *by);
        others
            .map(|(key, other)| (key, &mut other.exchange))
            .chain(strangers.map(|(key, stranger)| (key, &mut stranger.exchange)))
    }

    /// The events that `root` proves. A write comes after those that it rests on. One root at a time: with two in one
    /// list, each could speak for the other. A key that is not one of the roots of the shelf proves none.
    ///
    /// # Errors
    /// None on objects that were read from their texts: no object rests on itself.
    pub fn by(&self, root: &PublicKey) -> Result<Vec<Write<'_, R::Kind>>, ProdromeError> {
        let held = &self.held.dag;
        let order = held.linearise()?.iter();
        let proved = order.filter(|name| self.held.proves(root, name));
        let write = |name: &Hash| {
            let event = held.get(name)?.event()?;
            Some(Write { name: *name, event })
        };
        Ok(proved.filter_map(write).collect())
    }

    /// The person's own writes.
    fn written(&self) -> Result<Vec<Written<'_, R::Kind>>, String> {
        made(&self.held.dag, |name, event| self.wrote(name, event))
    }

    fn wrote(&self, name: &Hash, event: &R::Kind) -> bool {
        *event.actor() == self.writer.actor && self.held.proves(&self.writer.root, name)
    }

    /// Those of [`Shelf::by`] that stand. No later write that `root` proves replaced them. There are two
    /// where two people wrote apart.
    ///
    /// # Errors
    /// Those of [`Shelf::by`].
    pub fn latest(&self, root: &PublicKey) -> Result<Vec<Write<'_, R::Kind>>, ProdromeError> {
        let Some(proof) = self.held.proofs.get(root) else {
            return Ok(Vec::new());
        };
        let policy = Under(proof);
        let state = fold(&self.held.dag.nodes()?);
        let mut read_now = BTreeSet::new();
        for (_, writes) in state.entities() {
            let registers = read(writes, None, &policy);
            for register in R::Kind::registers(&self.vocabulary) {
                read_now.extend(registers.reading(register).iter().map(|write| write.name));
            }
        }
        let mut writes = self.by(root)?;
        writes.retain(|write| read_now.contains(&write.name));
        Ok(writes)
    }
}

fn words(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn letter(thing: &Thing) -> Option<Letter<SignedReport>> {
    Letter::parse(thing.text().ok()?).ok()
}

impl<R: Recorded> Store for Shelf<R> {
    type Event = R::Event;
    /// What a holder is to be given and is not known to have. It is empty when there is nothing to say.
    type Letter = Vec<Root>;
    type Answer = Line;

    fn seal(&mut self, event: &R::Event, at: u64) -> Result<ObjectKey, String> {
        let at = after(&self.written()?, self.writer.epoch.saturating_add(at))?;
        let print = R::print(event, at, self.writer.actor.as_str())?;
        let event = parse_event(&self.vocabulary, &print).map_err(words)?;
        self.pass();
        let name = self.write(event).map_err(words)?;
        Ok(ObjectKey(name.to_hex()))
    }

    fn letters(&self) -> Result<BTreeMap<Holder, Vec<Root>>, String> {
        let mut letters: BTreeMap<Holder, Vec<Root>> = BTreeMap::new();
        letters.insert(Holder::Device, self.unkept());
        let others = self.others.iter();
        let others = others.map(|(key, other)| (person(key), key, &other.exchange));
        let strangers = self.strangers.iter();
        let strangers =
            strangers.map(|(key, stranger)| (stranger.by.clone(), key, &stranger.exchange));
        for (by, key, exchange) in others.chain(strangers) {
            let letter = exchange
                .letter(&self.held.dag, self.writer.letter)
                .map_err(words)?;
            let signed = letter.map(|letter| letter.sign(&self.writer.secret, key).print());
            let letters = letters.entry(by).or_default();
            letters.extend(signed.map(|print| Root::of(Whose::Person, print.into())));
        }
        Ok(letters)
    }

    fn gives(letter: &Vec<Root>) -> bool {
        !letter.is_empty()
    }

    fn join(&mut self, from: &Holder, answer: &Line) -> Result<Joined, String> {
        self.pass();
        if let Line::Opened { .. } = answer {
            self.strangers.retain(|_, stranger| stranger.by != *from);
            for (_, exchange) in self.exchanges(from) {
                exchange.carried = Carried::Nothing;
            }
        }
        match (from, answer) {
            (Holder::Device, Line::Opened { things } | Line::Heard { things }) => {
                self.brought(things);
                self.follow();
            }
            (Holder::Device, Line::Took { things }) => {
                self.keep(things);
                self.device.follow(&self.held.dag, &self.kept, &self.checks);
            }
            (Holder::Other(_), Line::Opened { things } | Line::Heard { things }) => {
                self.open(from, things);
                self.follow();
            }
            (Holder::Other(_), Line::Took { things }) => {
                for letter in things.iter().filter_map(letter) {
                    for (reader, exchange) in self.exchanges(from) {
                        if let Ok((_, report)) = letter.report.clone().open(reader) {
                            exchange.carried(report, &letter.prints);
                        }
                    }
                }
            }
        }
        Ok(match answer {
            Line::Took { .. } => Joined::Took,
            Line::Opened { .. } | Line::Heard { .. } => Joined::Brought,
        })
    }

    fn own(&self) -> Result<Vec<Own<R::Event>>, String> {
        let root = &self.writer.root;
        let own = |Written { name, ms, event }: Written<'_, R::Kind>| {
            // Nobody here judges, so nobody refuses.
            let others = self.others.iter().map(|(key, other)| {
                let said = if other.part.proves(root, &name) {
                    Said::Has
                } else {
                    Said::NotYet
                };
                (key.as_str().to_owned(), said)
            });
            Some(Own {
                key: ObjectKey(name.to_hex()),
                at: ms.saturating_sub(self.writer.epoch),
                event: R::event(event)?,
                standing: Standing {
                    device: if self.device.proves(root, &name) {
                        Kept::Has
                    } else {
                        Kept::NotYet
                    },
                    others: others.collect(),
                },
            })
        };
        Ok(self.written()?.into_iter().filter_map(own).collect())
    }

    fn heads(&self) -> Result<Heads, String> {
        Ok(named(self.held.dag.tips()))
    }

    fn history(&self, heads: &Heads) -> Result<BTreeSet<ObjectKey>, String> {
        let history = self.held.dag.closure(hashes(heads));
        Ok(history
            .iter()
            .map(|name| ObjectKey(name.to_hex()))
            .collect())
    }
}

/// Opens a line between two shelves that are both here, and carries what each says to the other until neither has more
/// to say. It gives how many letters went.
///
/// # Errors
/// Those of [`Store::letters`].
pub fn meet<R: Recorded, S: Recorded>(
    one: &mut Shelf<R>,
    other: &mut Shelf<S>,
) -> Result<usize, String> {
    let open = || Line::Opened { things: Vec::new() };
    one.join(&other.me(), &open())?;
    other.join(&one.me(), &open())?;
    let mut went = 0;
    loop {
        let now = pass(one, other)? + pass(other, one)?;
        if now == 0 {
            return Ok(went);
        }
        went += now;
    }
}

/// Carries what `from` now says to `to`, and gives how many letters that was.
fn pass<R: Recorded, S: Recorded>(from: &mut Shelf<R>, to: &mut Shelf<S>) -> Result<usize, String> {
    let letters = from.letters()?.remove(&to.me()).into_iter().flatten();
    let things: Vec<Thing> = letters.map(|letter| letter.thing).collect();
    let went = things.len();
    let took = things.clone();
    from.join(&to.me(), &Line::Took { things: took })?;
    to.join(&from.me(), &Line::Heard { things })?;
    Ok(went)
}
