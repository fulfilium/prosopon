//! One set of objects whose writers sign them, and who else has which of them: the device, or another person's program.
//! [`Shelf`](crate::shelf::Shelf) is the store of a page that a server judges; here nobody judges, and a write counts
//! where a key that the reader trusts proves it.

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use prodrome::change::mk_change;
use prodrome::dag::Dag;
use prodrome::event::{Envelope, Hash, seal_hash};
use prodrome::exchange::{Letter, Peer, SignedReport};
use prodrome::fold::{Product, read};
use prodrome::genesis::Genesis;
use prodrome::literal::ProdromeError;
use prodrome::policy::{Policy, Standing};
use prodrome::registers::{deps_for, fold};
use prodrome::schema::Schema;
use prodrome::sign::{Checks, Proof, PublicKey, Registrar, Secret};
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

/// An event that a trusted key proves, and for whom it is proved: a holder is in `with` when what it has proves the
/// event too.
#[derive(Debug)]
pub struct Write<'a, E> {
    pub name: Hash,
    pub event: &'a E,
    pub with: BTreeSet<Holder>,
}

/// Letters, by the key of the program that each is for.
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

/// Another program, as this one knows it.
#[derive(Clone)]
struct Other {
    peer: Peer,
    /// The letter that was sent to it last. An answer equal to it waits for the clock ([`Shelf::due`]).
    sent: Option<Letter>,
    /// The names of `peer` that the device has.
    kept: BTreeSet<Hash>,
}

/// The print of an object while a letter is being made: its name, because the letter is asked for whole, and `carry`
/// chooses what goes.
fn by_name(name: &Hash) -> Vec<u8> {
    name.to_hex().into_bytes()
}

/// The letter that has names for prints, with the prints of those names up to `limit` bytes in total, and one at least.
/// The keys go first and a signature goes next to its object, so whoever reads this letter can use each change that it
/// brings.
fn carry<E: Schema>(held: &Dag<E>, letter: Letter, limit: usize) -> Letter {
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
    let prints = order.into_iter().filter_map(|name| held.print(name));
    let prints = prints.filter_map(|print| String::from_utf8(print).ok());
    let mut bytes = 0;
    let fits = prints.enumerate().take_while(|(n, print)| {
        bytes += print.len();
        *n == 0 || bytes <= limit
    });
    Letter {
        prints: fits.map(|(_, print)| print).collect(),
        report: letter.report,
    }
}

/// The store that one genesis begins, as the holder of one key has it.
#[derive(Clone)]
pub struct Shelf<E: Schema> {
    vocabulary: E::Vocabulary,
    genesis: Hash,
    /// It signs the events and the reports, so the two have one signer.
    secret: Secret,
    held: Dag<E>,
    /// The programs whose reports are believed, by the keys that sign them.
    others: BTreeMap<PublicKey, Other>,
    /// The objects that the device has.
    kept: BTreeSet<Hash>,
    checks: Rc<Checks>,
}

/// Every object that a proof proves binds, and no other.
struct Under(Proof);

impl<E: Schema> Policy<E> for Under {
    fn standing(&self, object: &Hash, _: &E) -> Standing {
        if self.0.proves(object) {
            Standing::Binds
        } else {
            Standing::Claims
        }
    }
}

impl<E: Schema> Shelf<E> {
    /// The shelf of the store that `genesis` begins, with the objects that every program of this person makes again, and
    /// the keys whose reports are believed.
    #[must_use]
    pub fn new(
        vocabulary: E::Vocabulary,
        genesis: Genesis,
        secret: Secret,
        first: impl IntoIterator<Item = Envelope<E>>,
        others: impl IntoIterator<Item = PublicKey>,
    ) -> Self {
        let genesis = Envelope::Genesis(genesis);
        let unheard = || Other {
            peer: Peer::new([]),
            sent: None,
            kept: BTreeSet::new(),
        };
        let mut shelf = Self {
            vocabulary,
            genesis: seal_hash(&genesis),
            secret,
            held: Dag::from_iter([]),
            others: others.into_iter().map(|key| (key, unheard())).collect(),
            kept: BTreeSet::new(),
            checks: Rc::new(Checks::new(CHECKS)),
        };
        for object in [genesis].into_iter().chain(first) {
            shelf.hold(object);
        }
        shelf
    }

    #[must_use]
    pub fn held(&self) -> &Dag<E> {
        &self.held
    }

    fn hold(&mut self, object: Envelope<E>) -> Hash {
        let name = seal_hash(&object);
        self.held.grow([(name, object)].into());
        name
    }

    /// Joins `texts`, each under the name that it has once it is read. A text that is no object is dropped alone.
    fn take(&mut self, texts: impl IntoIterator<Item = impl Into<Vec<u8>>>) {
        let arrived = Dag::from_texts(&self.vocabulary, texts);
        self.held.grow(arrived.objects().clone());
    }

    /// Writes `event` over the writes that it replaces, and signs it. The write is the two objects that are answered:
    /// the change, and its signature. Where the store has more than `TIPS` tips then, a snapshot covers them.
    ///
    /// # Errors
    /// `event` does not stand on the reading that it supersedes.
    pub fn seal(&mut self, event: E) -> Result<[Hash; 2], ProdromeError> {
        let store = self.held.key(&self.genesis);
        let deps = deps_for(&fold(&self.held.nodes()?), &store, &event)?;
        let change = self.hold(Envelope::Change(mk_change(self.genesis, deps, event)?));
        let signed = self.secret.sign_whole(&self.held, &change)?;
        let written = [change, self.hold(Envelope::Signed(signed))];
        if self.held.tips().len() > TIPS
            && let Attestation::Fresh(snapshot) = attest(&self.held, self.genesis)?
        {
            self.hold(Envelope::Snapshot(snapshot));
        }
        Ok(written)
    }

    /// Joins what the device has, from another run or another page. A thing that is not of this shelf changes nothing.
    pub fn join(&mut self, things: &[Thing]) {
        self.take(things.iter().map(Thing::bytes));
        for (key, names) in things.iter().filter_map(reported) {
            if let Some(other) = self.others.get_mut(&key) {
                other.peer.extend(names);
            }
        }
        self.kept(things);
    }

    /// The device said that it has `things`.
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
    }

    /// What the device has not said that it has: the texts of the objects, and what each other program reported.
    #[must_use]
    pub fn unkept(&self) -> Vec<Thing> {
        let names = self.held.objects().keys();
        let texts = names
            .filter(|name| !self.kept.contains(name))
            .filter_map(|name| self.held.print(name).map(Thing::from));
        let reports = self.others.iter().filter_map(|(key, other)| {
            let new = other.peer.names() - &other.kept;
            (!new.is_empty()).then(|| has(key, &new))
        });
        texts.chain(reports).collect()
    }

    fn proof(&self, root: &PublicKey, held: &Dag<E>) -> Proof {
        let registrar = Registrar::Roots([root.clone()].into());
        Proof::through(held, &registrar, &self.checks)
    }

    /// The names that each holder has.
    fn parts(&self) -> Result<Vec<(Holder, BTreeSet<Hash>)>, ProdromeError> {
        let device = (Holder::Device, self.kept.clone());
        let others = self.others.iter().map(|(key, other)| {
            let reached = other.peer.reached(&self.held)?;
            Ok((Holder::Key(key.clone()), reached.iter().copied().collect()))
        });
        [Ok(device)].into_iter().chain(others).collect()
    }

    /// The events that `root` proves, a write after those that it rests on. One root at a time: with two in one list,
    /// each could speak for the other.
    ///
    /// # Errors
    /// None on objects that were read from their texts: no object rests on itself.
    pub fn by(&self, root: &PublicKey) -> Result<Vec<Write<'_, E>>, ProdromeError> {
        let here = self.proof(root, &self.held);
        let mut with = Vec::new();
        for (holder, names) in self.parts()? {
            let objects = self.held.objects().iter();
            let has = objects.filter(|(name, _)| names.contains(name));
            let has = has.map(|(name, object)| (*name, object.clone())).collect();
            // An object whose parents the holder lacks waits there, and proves nothing yet.
            let mut part = Dag::from_iter([]);
            part.grow(has);
            with.push((holder, self.proof(root, &part)));
        }
        let proved = self
            .held
            .linearise()?
            .iter()
            .filter(|name| here.proves(name));
        let event = |name| Some((name, self.held.get(name)?.event()?));
        let write = |(name, event): (&Hash, _)| Write {
            name: *name,
            event,
            with: with
                .iter()
                .filter(|(_, proof)| proof.proves(name))
                .map(|(holder, _)| holder.clone())
                .collect(),
        };
        Ok(proved.filter_map(event).map(write).collect())
    }

    /// Those of [`Shelf::by`] that a register still reads: no later write that `root` proves replaced them. There are two
    /// where two people wrote apart.
    ///
    /// # Errors
    /// Those of [`Shelf::by`].
    pub fn latest(&self, root: &PublicKey) -> Result<Vec<Write<'_, E>>, ProdromeError> {
        let policy = Under(self.proof(root, &self.held));
        let state = fold(&self.held.nodes()?);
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
        letter: impl Fn(&Other, &Dag<E>) -> Result<Option<Letter>, ProdromeError>,
    ) -> Result<Letters, ProdromeError> {
        let mut sent = Letters::new();
        for (key, other) in &mut self.others {
            if let Some(letter) = letter(other, &self.held)? {
                other.sent = Some(letter.clone());
                sent.insert(key.clone(), letter.sign(&self.secret, key));
            }
        }
        Ok(sent)
    }

    /// The letter to each other program, owed or not, with the prints that fit `limit`: what a program sends when its
    /// connection opens, because the letters before it may be lost.
    ///
    /// # Errors
    /// Those of [`Shelf::by`].
    pub fn greet(&mut self, limit: usize) -> Result<Letters, ProdromeError> {
        self.send(|other, held| {
            let letter = other
                .peer
                .letter(held, |name| Some(by_name(name)), usize::MAX)?;
            Ok(Some(carry(held, letter, limit)))
        })
    }

    /// The letter to each other program with the prints of `written` alone, so that what waits for a program that is
    /// away does not go again with each write. Its next report says whether something else is missing.
    ///
    /// # Errors
    /// Those of [`Shelf::by`].
    pub fn tell(&mut self, written: &[Hash]) -> Result<Letters, ProdromeError> {
        self.send(|other, held| {
            let mut letter = other
                .peer
                .letter(held, |name| Some(by_name(name)), usize::MAX)?;
            let prints = written.iter().filter_map(|name| held.print(name));
            letter.prints = prints
                .filter_map(|print| String::from_utf8(print).ok())
                .collect();
            Ok(Some(letter))
        })
    }

    /// The letters that are owed when the program's clock ticks, also those that an answer held back.
    ///
    /// # Errors
    /// Those of [`Shelf::by`].
    pub fn due(&mut self, limit: usize) -> Result<Letters, ProdromeError> {
        self.send(|other, held| {
            let owed = other
                .peer
                .tell(held, |name| Some(by_name(name)), usize::MAX)?;
            Ok(owed.map(|letter| carry(held, letter, limit)))
        })
    }

    /// Joins the prints of `letters`, and answers whoever wrote one or lacks what they brought. An answer equal to the
    /// last letter tells nothing new, so it waits for the clock ([`Shelf::due`]): two programs that refuse an object of
    /// each other would answer without end. A writer that is not believed here is answered and forgotten, and a report
    /// that is signed for another reader says nothing.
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
        let mut sent = self.send(|other, held| {
            let owed = other
                .peer
                .tell(held, |name| Some(by_name(name)), usize::MAX)?;
            let owed = owed.map(|letter| carry(held, letter, limit));
            Ok(owed.filter(|letter| Some(letter) != other.sent.as_ref()))
        })?;
        for (key, peer) in strangers {
            if let Some(letter) = peer.tell(&self.held, |name| Some(by_name(name)), usize::MAX)? {
                let letter = carry(&self.held, letter, limit).sign(&self.secret, &key);
                sent.insert(key, letter);
            }
        }
        Ok(sent)
    }
}
