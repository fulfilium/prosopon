//! One set of objects whose writers sign them, and who else has which of them: the device, or another person's program.
//! [`Shelf`](crate::shelf::Shelf) is the store of a page that a server judges; here nobody judges, and a write counts
//! where a key that the reader trusts proves it.

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use prodrome::change::mk_change;
use prodrome::dag::Dag;
use prodrome::event::{Actor, Envelope, Hash, seal_hash};
use prodrome::exchange::{Letter, Peer, Report, SignedReport};
use prodrome::fold::{Product, read};
use prodrome::genesis::Genesis;
use prodrome::literal::ProdromeError;
use prodrome::policy::{Policy, Standing};
use prodrome::registers::{deps_for, fold};
use prodrome::schema::Schema;
use prodrome::sign::{Checks, KeyAdded, Proof, PublicKey, Registrar, Secret};
use prodrome::snapshot::{Attestation, attest};
use prosopon::kept::Thing;

/// How many checked signatures a shelf remembers.
const CHECKS: usize = 1 << 16;

/// How many tips a shelf writes over. A report has a name of 64 characters for each tip, and the signature of a change
/// that was replaced stays a tip, because no change may rest on it.
const TIPS: usize = 32;

/// Who can have an object besides this program.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Holder {
    Device,
    /// The program that signs its reports with this key.
    Key(PublicKey),
}

/// An event that a trusted key proves. A holder is in `with` when what it has proves the event too.
#[derive(Debug)]
pub struct Write<'a, E> {
    pub name: Hash,
    pub event: &'a E,
    pub with: BTreeSet<Holder>,
}

/// Letters by the key that each is for.
pub type Letters = BTreeMap<PublicKey, Letter<SignedReport>>;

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
        if taken.is_empty() {
            return;
        }
        // `Proof::grow` checks each signature that it reads, and a new proof looks them up in `checks`. So where most
        // of the objects are new, as at a load, a new proof costs less.
        let most = taken.len() > self.dag.objects().len() / 2;
        for (root, proof) in &mut self.proofs {
            if most {
                *proof = Proof::through(&self.dag, &under(root), checks);
            } else {
                proof.grow(&self.dag, &taken);
            }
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

/// Another program, as this one knows it.
#[derive(Clone)]
struct Other<E> {
    peer: Peer,
    /// The names of `peer` that the device has.
    kept: BTreeSet<Hash>,
    /// The objects of the store that it has: those that `peer` has reached.
    part: Part<E>,
}

/// The print of an object while a letter is being made: its name, because the letter is asked for whole, and `carry`
/// chooses what goes.
fn by_name(name: &Hash) -> Vec<u8> {
    name.to_hex().into_bytes()
}

/// A letter that begins, with names for prints.
fn begin<E: Schema>(peer: &mut Peer, held: &Dag<E>, limit: usize) -> Result<Letter, ProdromeError> {
    carry(
        held,
        peer.begin(held, |name| Some(by_name(name)), usize::MAX)?,
        limit,
    )
}

/// The answer that `peer` owes to what it heard, if it owes one.
fn answer<E: Schema>(
    peer: &mut Peer,
    held: &Dag<E>,
    limit: usize,
) -> Result<Option<Letter>, ProdromeError> {
    let answer = peer.answer(held, |name| Some(by_name(name)), usize::MAX)?;
    answer.map(|letter| carry(held, letter, limit)).transpose()
}

/// The letter that has names for prints, with the prints of those names up to `limit` bytes in total, and one at least.
/// The keys go first and a signature goes next to its object, so whoever reads this letter can use each change that it
/// brings.
///
/// The report also states the tips of what goes, as it does when [`Peer::begin`] cuts a letter itself. The reader
/// reports them back, and the next letter goes on from there. Without them, two that share more than `limit` bytes and
/// know no tip of each other would send the same first prints for ever.
fn carry<E: Schema>(held: &Dag<E>, letter: Letter, limit: usize) -> Result<Letter, ProdromeError> {
    let names: Vec<Hash> = letter.prints.iter().flat_map(Hash::new).collect();
    let place: BTreeMap<&Hash, usize> = names.iter().zip(0..).collect();
    let mut order: Vec<&Hash> = names.iter().collect();
    // The names come parents first, and the sort is stable: a signature stays after its object. The object of one whose
    // object went before has no place, and comes first. No change rests on the key that proves it.
    order.sort_by_key(|name| {
        let object = match held.get(name) {
            Some(Envelope::Signed(signed)) => &signed.object,
            _ => *name,
        };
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
    let (Report::Begin { both, more } | Report::Answer { both, more }) = &mut report;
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
#[derive(Clone)]
pub struct Shelf<E: Schema> {
    vocabulary: E::Vocabulary,
    genesis: Hash,
    /// It signs the events and the reports, so the two have one signer.
    secret: Secret,
    held: Part<E>,
    /// The programs whose reports are believed, by the keys that sign them.
    others: BTreeMap<PublicKey, Other<E>>,
    /// The names of the objects that the device has.
    kept: BTreeSet<Hash>,
    /// The objects of `held` that `kept` names.
    device: Part<E>,
    checks: Rc<Checks>,
}

/// Every object that a proof proves binds, and no other.
struct Under<'p>(&'p Proof);

impl<E: Schema> Policy<E> for Under<'_> {
    fn standing(&self, object: &Hash, _: &E) -> Standing {
        if self.0.proves(object) {
            Standing::Binds
        } else {
            Standing::Claims
        }
    }
}

impl<E: Schema> Shelf<E> {
    /// The store that `genesis` begins. `roots` are the keys that the shelf trusts to say whose a key is, and it reads
    /// under each of them. `first` has the objects that every program of this person makes again, and `others` the keys
    /// whose reports are believed.
    #[must_use]
    pub fn new(
        vocabulary: E::Vocabulary,
        genesis: Genesis,
        secret: Secret,
        roots: impl IntoIterator<Item = PublicKey>,
        first: impl IntoIterator<Item = Envelope<E>>,
        others: impl IntoIterator<Item = PublicKey>,
    ) -> Self {
        let genesis = Envelope::Genesis(genesis);
        let roots: BTreeSet<PublicKey> = roots.into_iter().collect();
        let unheard = || Other {
            peer: Peer::new([]),
            kept: BTreeSet::new(),
            part: Part::new(&roots),
        };
        let mut shelf = Self {
            vocabulary,
            genesis: seal_hash(&genesis),
            secret,
            held: Part::new(&roots),
            others: others.into_iter().map(|key| (key, unheard())).collect(),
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

    #[must_use]
    pub fn held(&self) -> &Dag<E> {
        &self.held.dag
    }

    /// Brings each holder's part up to what the holder has. It runs after each change of `held`, of `kept` or of what
    /// a peer has reached.
    fn follow(&mut self) {
        self.device.follow(&self.held.dag, &self.kept, &self.checks);
        for other in self.others.values_mut() {
            // A history with no order has no reach, and `by` refuses it when it asks for the order.
            if let Ok(reached) = other.peer.reached(&self.held.dag) {
                other
                    .part
                    .follow(&self.held.dag, reached.iter(), &self.checks);
            }
        }
    }

    fn hold(&mut self, object: Envelope<E>) -> Hash {
        let name = seal_hash(&object);
        self.held.grow([(name, object)].into(), &self.checks);
        name
    }

    /// Joins `texts`, each under the name that it has once it is read. A text that is no object is dropped alone.
    fn take(&mut self, texts: impl IntoIterator<Item = impl Into<Vec<u8>>>) {
        let arrived = Dag::from_texts(&self.vocabulary, texts);
        self.held.grow(arrived.objects().clone(), &self.checks);
    }

    /// Writes and signs `event`. It stands over the writes that it replaces. The two objects of the write are
    /// answered: the change, and its signature. Where the store has more than `TIPS` tips then, a snapshot covers
    /// them.
    ///
    /// # Errors
    /// `event` does not stand on the reading that it supersedes.
    pub fn seal(&mut self, event: E) -> Result<[Hash; 2], ProdromeError> {
        let written = self.write(event);
        // A write that failed can have left its change held.
        self.follow();
        written
    }

    fn write(&mut self, event: E) -> Result<[Hash; 2], ProdromeError> {
        let store = self.held.dag.key(&self.genesis);
        let deps = deps_for(&fold(&self.held.dag.nodes()?), &store, &event)?;
        let change = self.hold(Envelope::Change(mk_change(self.genesis, deps, event)?));
        let signed = self.secret.sign_whole(&self.held.dag, &change)?;
        let written = [change, self.hold(Envelope::Signed(signed))];
        if self.held.dag.tips().len() > TIPS
            && let Attestation::Fresh(snapshot) = attest(&self.held.dag, self.genesis)?
        {
            self.hold(Envelope::Snapshot(snapshot));
        }
        Ok(written)
    }

    /// Joins what the device has. Another run or another page kept it there. A thing that is not of this shelf changes
    /// nothing.
    pub fn join(&mut self, things: &[Thing]) {
        self.take(things.iter().map(Thing::bytes));
        for (key, names) in things.iter().filter_map(reported) {
            if let Some(other) = self.others.get_mut(&key) {
                other.peer.extend(names);
            }
        }
        self.kept(things);
    }

    /// The device has `things`.
    pub fn kept(&mut self, things: &[Thing]) {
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
        self.follow();
    }

    /// What the device has not reported. These are the texts of the objects, and what each other program reported.
    #[must_use]
    pub fn unkept(&self) -> Vec<Thing> {
        let names = self.held.dag.objects().keys();
        let texts = names
            .filter(|name| !self.kept.contains(name))
            .filter_map(|name| self.held.dag.print(name).map(Thing::from));
        let reports = self.others.iter().filter_map(|(key, other)| {
            let new = other.peer.names() - &other.kept;
            (!new.is_empty()).then(|| has(key, &new))
        });
        texts.chain(reports).collect()
    }

    /// The events that `root` proves. A write comes after those that it rests on. One root at a time: with two in one
    /// list, each could speak for the other. A key that is not one of the roots of the shelf proves none.
    ///
    /// # Errors
    /// None on objects that were read from their texts: no object rests on itself.
    pub fn by(&self, root: &PublicKey) -> Result<Vec<Write<'_, E>>, ProdromeError> {
        let device = (Holder::Device, &self.device);
        let others = self.others.iter();
        let others = others.map(|(key, other)| (Holder::Key(key.clone()), &other.part));
        let holders: Vec<(Holder, &Part<E>)> = [device].into_iter().chain(others).collect();
        let held = &self.held.dag;
        let order = held.linearise()?.iter();
        let proved = order.filter(|name| self.held.proves(root, name));
        let event = |name| Some((name, held.get(name)?.event()?));
        let write = |(name, event): (&Hash, _)| Write {
            name: *name,
            event,
            with: holders
                .iter()
                .filter(|(_, part)| part.proves(root, name))
                .map(|(holder, _)| holder.clone())
                .collect(),
        };
        Ok(proved.filter_map(event).map(write).collect())
    }

    /// Those of [`Shelf::by`] that stand. No later write that `root` proves replaced them. There are two
    /// where two people wrote apart.
    ///
    /// # Errors
    /// Those of [`Shelf::by`].
    pub fn latest(&self, root: &PublicKey) -> Result<Vec<Write<'_, E>>, ProdromeError> {
        let Some(proof) = self.held.proofs.get(root) else {
            return Ok(Vec::new());
        };
        let policy = Under(proof);
        let state = fold(&self.held.dag.nodes()?);
        let mut read_now = BTreeSet::new();
        for (_, writes) in state.entities() {
            let registers = read(writes, None, &policy);
            for register in E::registers(&self.vocabulary) {
                read_now.extend(registers.reading(register).iter().map(|write| write.name));
            }
        }
        let mut writes = self.by(root)?;
        writes.retain(|write| read_now.contains(&write.name));
        Ok(writes)
    }

    /// Sends each other program the letter that `letter` finds for it, by the key that it is for.
    fn send(
        &mut self,
        mut letter: impl FnMut(&mut Peer, &Dag<E>) -> Result<Option<Letter>, ProdromeError>,
    ) -> Result<Letters, ProdromeError> {
        let mut sent = Letters::new();
        for (key, other) in &mut self.others {
            if let Some(letter) = letter(&mut other.peer, &self.held.dag)? {
                sent.insert(key.clone(), letter.sign(&self.secret, key));
            }
        }
        Ok(sent)
    }

    /// A letter to each program, owed or not. It has the prints that fit `limit`. A program sends it when its
    /// connection opens. Each program answers it, so what was lost before goes again, whichever side lost it.
    ///
    /// # Errors
    /// Those of [`Shelf::by`].
    pub fn greet(&mut self, limit: usize) -> Result<Letters, ProdromeError> {
        self.send(|peer, held| Ok(Some(begin(peer, held, limit)?)))
    }

    /// A letter to each program with `written` alone. What waits for a program that is away does not go again with
    /// each write. Its answer says whether something else is missing.
    ///
    /// # Errors
    /// Those of [`Shelf::by`].
    pub fn tell(&mut self, written: &[Hash]) -> Result<Letters, ProdromeError> {
        self.send(|peer, held| {
            // The report as `begin` of the peer wrote it: it names every tip, and so what was written.
            let mut letter = peer.begin(held, |name| Some(by_name(name)), usize::MAX)?;
            let prints = written.iter().filter_map(|name| held.print(name));
            letter.prints = prints
                .filter_map(|print| String::from_utf8(print).ok())
                .collect();
            Ok(Some(letter))
        })
    }

    /// The letters owed at a tick of the clock. A program that owes nothing gets none.
    ///
    /// # Errors
    /// Those of [`Shelf::by`].
    pub fn due(&mut self, limit: usize) -> Result<Letters, ProdromeError> {
        self.send(|peer, held| {
            if peer.owes(held)? {
                begin(peer, held, limit).map(Some)
            } else {
                Ok(None)
            }
        })
    }

    /// Joins `letters` and answers them. A letter of [`greet`](Shelf::greet), [`tell`](Shelf::tell) or
    /// [`due`](Shelf::due) is answered once. Answers to answers end by the rule of
    /// [`Peer::answer`]. A writer that is not believed here is answered and forgotten, and a report that is signed for
    /// another reader says nothing.
    ///
    /// # Errors
    /// Those of [`Shelf::by`].
    pub fn exchange(
        &mut self,
        letters: impl IntoIterator<Item = Letter<SignedReport>>,
        limit: usize,
    ) -> Result<Letters, ProdromeError> {
        let reader = self.secret.public();
        let mut strangers: BTreeMap<PublicKey, Peer> = BTreeMap::new();
        for letter in letters {
            self.take(letter.prints);
            if let Ok((key, report)) = letter.report.open(&reader) {
                let peer = match self.others.get_mut(&key) {
                    Some(other) => &mut other.peer,
                    None => strangers.entry(key).or_insert_with(|| Peer::new([])),
                };
                peer.hear(report);
            }
        }
        self.follow();
        let mut sent = self.send(|peer, held| answer(peer, held, limit))?;
        for (key, mut peer) in strangers {
            if let Some(letter) = answer(&mut peer, &self.held.dag, limit)? {
                let letter = letter.sign(&self.secret, &key);
                sent.insert(key, letter);
            }
        }
        Ok(sent)
    }
}

#[cfg(test)]
mod tests {
    use prodrome::declared::{Declaration, Declared};
    use prodrome::event::parse_event;
    use prodrome::genesis::mk_genesis;
    use prodrome::sign::mk_key_revoked;
    use proptest::prelude::*;

    use super::*;

    const SCHEMA: &str = "Schema(key='id', events=(\
        Event(name='Said', fields=(Field(name='id', type=Text()), Field(name='at', type=Instant()), \
        Field(name='actor', type=Text()))),), registers=())";

    fn secret(of: char) -> Secret {
        Secret::new(&of.to_string().repeat(64)).expect("a seed")
    }

    /// Two roots, each of which adds a key of its own, that key's changes, and the revocation of the first key over
    /// half of its changes.
    fn objects() -> Vec<Envelope<Declared>> {
        let schema = Declaration::admit(SCHEMA).expect("a schema");
        let start = mk_genesis("law", &"0".repeat(32)).expect("a genesis");
        let begun = Envelope::Genesis(start.clone());
        let genesis = seal_hash(&begun);
        let mut held = Dag::from_iter([]);
        let mut all = Vec::new();
        let mut add = |held: &mut Dag<Declared>, object: Envelope<Declared>| {
            let name = seal_hash(&object);
            held.grow([(name, object.clone())].into());
            all.push(object);
            name
        };
        add(&mut held, begun);
        for (root, actor, key) in [('a', "ada", 'c'), ('b', "bo", 'd')] {
            let actor = Actor::new(actor).expect("an actor");
            for object in super::added(
                &start,
                &secret(root),
                &[(actor.clone(), secret(key).public())],
            ) {
                add(&mut held, object);
            }
            let mut deps = Vec::new();
            for n in 0..6 {
                let text = format!(
                    "Said(id='{key}{n}', at=datetime(2026, 1, 1, 9, 0, 0), actor='{}')",
                    actor.as_str()
                );
                let event = parse_event::<Declared>(&schema, &text).expect("an event");
                let change = mk_change(genesis, deps, event).expect("a change");
                let change = add(&mut held, Envelope::Change(change));
                let signed = secret(key).sign_whole(&held, &change).expect("signed");
                add(&mut held, Envelope::Signed(signed));
                deps = vec![change];
                if n == 2 && actor.as_str() == "ada" {
                    let revoked =
                        mk_key_revoked(genesis, deps.clone(), actor.clone(), secret(key).public());
                    let revoked = Envelope::KeyRevoked(revoked.expect("tips"));
                    let revoked = add(&mut held, revoked);
                    add(&mut held, Envelope::Signed(secret(root).sign(&revoked)));
                }
            }
        }
        all
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(16))]

        /// Whatever arrives, in whatever order, again or not, each proof that a part keeps is the proof of what it has.
        #[test]
        fn a_kept_proof_is_the_proof_of_the_part(
            arrivals in prop::collection::vec(prop::collection::vec(any::<prop::sample::Index>(), 0..12), 0..12),
        ) {
            let objects = objects();
            let roots: BTreeSet<PublicKey> = [secret('a').public(), secret('b').public()].into();
            let checks = Checks::new(CHECKS);
            let mut part = Part::new(&roots);
            for arrived in arrivals {
                let arrived = arrived.iter().map(|at| at.get(&objects).clone());
                part.grow(arrived.map(|object| (seal_hash(&object), object)).collect(), &checks);
                for (root, proof) in &part.proofs {
                    prop_assert_eq!(proof, &Proof::of(&part.dag, &under(root)));
                }
            }
        }
    }
}
