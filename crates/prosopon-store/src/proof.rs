//! Who proves whose a write is: the first of the two choices of a [`Shelf`](crate::shelf::Shelf).

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use ed25519_dalek::{Signer as _, SigningKey};
use prodrome::dag::Dag;
use prodrome::event::{Actor, Envelope, Hash, seal_hash};
use prodrome::exchange::Letter;
use prodrome::genesis::Genesis;
use prodrome::literal::codec::Literal as _;
use prodrome::literal::{ProdromeError, print_literal};
use prodrome::schema::Schema;
use prodrome::sign::{Checks, KeyAdded, Proof, PublicKey, Registrar, Secret};
use prodrome::snapshot::{Attestation, attest};
use prosopon::kept::{Thing, Unsigned};

use crate::objects::Objects;
use crate::run::Run;

/// How many checked signatures a shelf remembers.
const CHECKS: usize = 1 << 16;

/// How many tips a shelf writes over. A report has a name of 64 characters for each tip, and the signature of a change
/// that was replaced stays a tip, because no change may rest on it.
const TIPS: usize = 32;

/// Who proves whose a write is.
pub trait Proves: Sized + 'static {
    /// What a writer is known by. A page has no more than this.
    type Key: Clone;
    /// What a store of record proves its own writes with.
    type Secret: Clone;
    /// What some objects prove.
    type Proof: Clone;
    /// Who brings a letter to a store of record, as its host knows them.
    type Sender;
    /// Who stands behind a write, as a judge is told.
    type By;

    fn key(secret: &Self::Secret) -> Self::Key;

    /// Whether `object` says nothing until somebody signs it.
    fn needs<E: Schema>(object: &Envelope<E>) -> bool;

    /// Whether `object`, which the writer of `objects` says, still lacks the signature of the writer's key. `signed`
    /// says that a signature of it is held.
    fn lacks<E: Schema>(objects: &Objects<E, Self>, object: &Envelope<E>, signed: bool) -> bool;

    /// The one of `asked` that `object` is a signature of by `key`.
    fn signs<E: Schema>(
        key: &Self::Key,
        asked: &BTreeSet<Hash>,
        object: &Envelope<E>,
    ) -> Option<Hash>;

    /// What makes a signature of `name` once the device has signed it.
    fn unsigned(key: &Self::Key, name: &Hash) -> Option<Unsigned>;

    fn signature<E: Schema>(secret: &Self::Secret, name: &Hash) -> Option<Envelope<E>>;

    /// The proof of no objects.
    fn begin<E: Schema>(key: &Self::Key) -> Self::Proof;

    /// Continues the proof of `dag` over `taken`, which it took since.
    fn grow<E: Schema>(proof: &mut Self::Proof, dag: &Dag<E>, taken: &[Hash]);

    /// Whether `dag` shows that the actor of the write `name` made it.
    fn proves<E: Schema>(proof: &Self::Proof, key: &Self::Key, dag: &Dag<E>, name: &Hash) -> bool;

    /// Who stands behind each write of `names` that `objects` proves. A write that is not proven is not in the answer.
    fn by<E: Schema>(
        objects: &Objects<E, Self>,
        names: &BTreeSet<Hash>,
        from: &Self::Sender,
    ) -> BTreeMap<Hash, Self::By>;

    /// Whether `objects` proves that its own writer made the write `name`.
    fn own<E: Schema>(objects: &Objects<E, Self>, name: &Hash, event: &E) -> bool;

    /// Adds to `objects`, after a write of its writer, what else the writer says so that the write is proven once it is
    /// signed.
    ///
    /// # Errors
    /// The history has no honest reading.
    fn prove<E: Schema>(objects: &mut Objects<E, Self>) -> Result<(), ProdromeError>;
}

/// The server knows who is signed in, so a write has its actor's name and no proof.
pub enum Session {}

impl Proves for Session {
    type Key = ();
    type Secret = ();
    type Proof = ();
    /// The person who is signed in.
    type Sender = Actor;
    /// The person who was signed in where the write arrived. A page gives back the writes of others too, so the actor
    /// that the write names can be another.
    type By = Actor;

    fn key((): &()) {}

    fn needs<E: Schema>(_: &Envelope<E>) -> bool {
        false
    }

    fn lacks<E: Schema>(_: &Objects<E, Self>, _: &Envelope<E>, _: bool) -> bool {
        false
    }

    fn signs<E: Schema>((): &(), _: &BTreeSet<Hash>, _: &Envelope<E>) -> Option<Hash> {
        None
    }

    fn unsigned((): &(), _: &Hash) -> Option<Unsigned> {
        None
    }

    fn signature<E: Schema>((): &(), _: &Hash) -> Option<Envelope<E>> {
        None
    }

    fn begin<E: Schema>((): &()) {}

    fn grow<E: Schema>((): &mut (), _: &Dag<E>, _: &[Hash]) {}

    fn proves<E: Schema>((): &(), (): &(), dag: &Dag<E>, name: &Hash) -> bool {
        dag.objects().contains_key(name)
    }

    fn by<E: Schema>(
        _: &Objects<E, Self>,
        names: &BTreeSet<Hash>,
        from: &Actor,
    ) -> BTreeMap<Hash, Actor> {
        names.iter().map(|name| (*name, from.clone())).collect()
    }

    /// No write shows it: who is signed in says who brings it, and not who made it.
    fn own<E: Schema>(_: &Objects<E, Self>, _: &Hash, _: &E) -> bool {
        false
    }

    fn prove<E: Schema>(_: &mut Objects<E, Self>) -> Result<(), ProdromeError> {
        Ok(())
    }
}

/// A key signs each write, and a root says whose the key is.
pub enum Signed {}

/// The key of a person's program, and the roots it trusts. A page has the [`PublicKey`], because its device signs. A
/// store of record has the [`Secret`].
#[derive(Clone)]
pub struct Keys<K = PublicKey> {
    /// It signs the writes and the reports, so the two have one signer.
    pub key: K,
    /// The key that proves that `key` is the actor's.
    pub root: PublicKey,
    /// The other keys that the shelf trusts to say whose a key is: it reads under each of them and under `root`.
    pub roots: BTreeSet<PublicKey>,
}

/// The proof of some objects under each root.
#[derive(Clone)]
pub struct Proofs {
    under: BTreeMap<PublicKey, Proof>,
    checks: Rc<Checks>,
}

impl Proofs {
    pub(crate) fn under(&self, root: &PublicKey) -> Option<&Proof> {
        self.under.get(root)
    }

    pub(crate) fn roots(&self) -> impl Iterator<Item = &PublicKey> {
        self.under.keys()
    }
}

impl Proves for Signed {
    type Key = Keys;
    type Secret = Keys<Secret>;
    type Proof = Proofs;
    /// The letter's writes are signed, so who brings it says nothing.
    type Sender = ();
    /// The key that signed it for its actor.
    type By = PublicKey;

    fn key(secret: &Keys<Secret>) -> Keys {
        let Keys { key, root, roots } = secret;
        Keys {
            key: key.public(),
            root: root.clone(),
            roots: roots.clone(),
        }
    }

    fn needs<E: Schema>(object: &Envelope<E>) -> bool {
        match object {
            Envelope::Sealed { .. }
            | Envelope::Woven { .. }
            | Envelope::Change(_)
            | Envelope::KeyAdded(_)
            | Envelope::KeyRevoked(_) => true,
            Envelope::Genesis(_) | Envelope::Snapshot(_) | Envelope::Signed(_) => false,
        }
    }

    /// A write is said by its actor and by nobody else. Two people can say whose a key is in the same words, which are
    /// one object, so what says whose the writer's own key is needs the writer's own signature.
    fn lacks<E: Schema>(objects: &Objects<E, Self>, object: &Envelope<E>, signed: bool) -> bool {
        if *object == introduced(objects) {
            introduces(objects)
        } else {
            let mine = |event: &E| *event.actor() == objects.writer().actor;
            Self::needs(object) && !signed && object.event().is_none_or(mine)
        }
    }

    fn signs<E: Schema>(keys: &Keys, asked: &BTreeSet<Hash>, object: &Envelope<E>) -> Option<Hash> {
        let Envelope::Signed(signed) = object else {
            return None;
        };
        let answers = asked.contains(&signed.object) && signed.key == keys.key && signed.verifies();
        answers.then_some(signed.object)
    }

    fn unsigned(keys: &Keys, name: &Hash) -> Option<Unsigned> {
        let (name, key) = (name.to_hex(), &keys.key);
        Some(Unsigned {
            says: format!("prodrome object {name}"),
            before: format!("Signed(object='{name}', key='{key}', signature='"),
            after: "')".to_owned(),
        })
    }

    fn signature<E: Schema>(secret: &Keys<Secret>, name: &Hash) -> Option<Envelope<E>> {
        Some(Envelope::Signed(secret.key.sign(name)))
    }

    fn begin<E: Schema>(keys: &Keys) -> Proofs {
        let none = Dag::<E>::from_iter([]);
        let under = keys.roots.iter().chain([&keys.root]).map(|root| {
            let registrar = Registrar::Roots([root.clone()].into());
            (root.clone(), Proof::of(&none, &registrar))
        });
        Proofs {
            under: under.collect(),
            checks: Rc::new(Checks::new(CHECKS)),
        }
    }

    fn grow<E: Schema>(proofs: &mut Proofs, dag: &Dag<E>, taken: &[Hash]) {
        for proof in proofs.under.values_mut() {
            proof.grow(dag, taken, &proofs.checks);
        }
    }

    fn proves<E: Schema>(proofs: &Proofs, keys: &Keys, _: &Dag<E>, name: &Hash) -> bool {
        proofs
            .under(&keys.root)
            .is_some_and(|proof| proof.proves(name))
    }

    fn by<E: Schema>(
        objects: &Objects<E, Self>,
        names: &BTreeSet<Hash>,
        (): &(),
    ) -> BTreeMap<Hash, PublicKey> {
        let held = objects.held().objects();
        let mut signers: BTreeMap<Hash, BTreeMap<PublicKey, BTreeSet<Hash>>> = BTreeMap::new();
        for (name, object) in held {
            if let Envelope::Signed(signed) = object
                && names.contains(&signed.object)
                && objects.proves(&signed.object)
            {
                let keys = signers.entry(signed.object).or_default();
                keys.entry(signed.key.clone()).or_default().insert(*name);
            }
        }
        // A proof says that some key speaks for the actor, and not which. With one key it is that one, however many
        // signatures it made. With more, each is asked alone, in their order, until one does.
        let speaks = |write: &Hash, one: &PublicKey, keys: &BTreeMap<_, BTreeSet<Hash>>| {
            let mut alone = objects.none().clone();
            let others = keys.iter().filter(|(key, _)| *key != one);
            let others: BTreeSet<&Hash> = others.flat_map(|(_, signatures)| signatures).collect();
            let rest = held.iter().filter(|(name, _)| !others.contains(name));
            alone.grow(rest.map(|(name, object)| (*name, object.clone())).collect());
            alone.proves(&objects.writer().key, write)
        };
        let by = signers.iter().filter_map(|(write, keys)| {
            let mut asked = keys.keys();
            let key = asked.find(|key| keys.len() == 1 || speaks(write, key, keys))?;
            Some((*write, key.clone()))
        });
        by.collect()
    }

    fn own<E: Schema>(objects: &Objects<E, Self>, name: &Hash, event: &E) -> bool {
        objects.wrote(name, event)
    }

    /// A writer who trusts their own key also says whose key it is, the first time. Where the history has more than
    /// `TIPS` tips then, a snapshot covers them.
    fn prove<E: Schema>(objects: &mut Objects<E, Self>) -> Result<(), ProdromeError> {
        if introduces(objects) {
            objects.say(introduced(objects));
        }
        if objects.history().tips().len() > TIPS
            && let Attestation::Fresh(snapshot) = attest(objects.history(), *objects.genesis())?
        {
            objects.say(Envelope::Snapshot(snapshot));
        }
        Ok(())
    }
}

/// What says that the writer's key is the writer's.
fn introduced<E: Schema>(objects: &Objects<E, Signed>) -> Envelope<E> {
    let Writer { actor, key, .. } = objects.writer();
    speaks_for(*objects.genesis(), actor, &key.key)
}

/// Whether the writer trusts their own key, and that key has not said yet whose it is.
fn introduces<E: Schema>(objects: &Objects<E, Signed>) -> bool {
    let Writer { actor, key, .. } = objects.writer();
    let genesis = Some(*objects.genesis());
    let proof = objects.proof().under(&key.root);
    key.key == key.root && !proof.is_some_and(|proof| proof.keyed(&genesis, actor))
}

/// `letter`, whose report `key` has to sign for the holder of `reader`.
pub(crate) fn unsigned_letter(letter: &Letter, key: &PublicKey, reader: &PublicKey) -> Unsigned {
    let report = print_literal(&letter.report.to_value());
    let prints = print_literal(&letter.prints.to_value());
    Unsigned {
        says: format!("prodrome report {reader} {report}"),
        before: format!("Letter(report=SignedReport(report={report}, key='{key}', signature='"),
        after: format!("'), prints={prints})"),
    }
}

/// The thing that `unsigned` is once `secret` has signed it, in a program that has the secret itself.
///
/// # Errors
/// The secret's seed has no reading, which is a mistake of its maker.
pub fn signed(unsigned: &Unsigned, secret: &Secret) -> Result<Thing, String> {
    let seed = secret.expose_seed();
    let digits = seed.as_bytes().chunks(2);
    let bytes = digits.map(|two| u8::from_str_radix(&String::from_utf8_lossy(two), 16));
    let bytes: Vec<u8> = bytes.collect::<Result<_, _>>().map_err(|e| e.to_string())?;
    let key = SigningKey::try_from(bytes.as_slice()).map_err(|e| e.to_string())?;
    let signature = key.sign(unsigned.says.as_bytes()).to_bytes();
    Ok(unsigned.with(&signature.map(|byte| format!("{byte:02x}")).concat()))
}

/// The person who writes, and how this program speaks for them: `K` is what it proves their writes with.
#[derive(Clone)]
pub struct Writer<K> {
    pub run: Run,
    pub actor: Actor,
    pub key: K,
    /// The wall clock, in ms since 1970, when the page's clock read zero.
    pub epoch: u64,
}

impl Writer<()> {
    /// The person who is signed in as `actor`.
    ///
    /// # Errors
    /// `actor` is no name of an actor.
    pub fn session(run: Run, actor: &str, epoch: u64) -> Result<Self, String> {
        Ok(Self {
            run,
            actor: Actor::new(actor).map_err(|e| e.to_string())?,
            key: (),
            epoch,
        })
    }
}

/// Some or all of the objects of a shelf, with their proof. The proof is the proof of `dag` as it now is: `dag` changes
/// only through [`Proven::grow`].
pub(crate) struct Proven<E, P: Proves> {
    dag: Dag<E>,
    proof: P::Proof,
}

impl<E: Clone, P: Proves> Clone for Proven<E, P> {
    fn clone(&self) -> Self {
        Self {
            dag: self.dag.clone(),
            proof: self.proof.clone(),
        }
    }
}

impl<E: Schema, P: Proves> Proven<E, P> {
    pub(crate) fn new(key: &P::Key) -> Self {
        Self {
            dag: Dag::from_iter([]),
            proof: P::begin::<E>(key),
        }
    }

    pub(crate) fn dag(&self) -> &Dag<E> {
        &self.dag
    }

    pub(crate) fn proof(&self) -> &P::Proof {
        &self.proof
    }

    pub(crate) fn proves(&self, key: &P::Key, name: &Hash) -> bool {
        P::proves(&self.proof, key, &self.dag, name)
    }

    /// Adds `arrived`, and continues the proof over what it took.
    pub(crate) fn grow(&mut self, arrived: BTreeMap<Hash, Envelope<E>>) {
        let taken = self.dag.grow(arrived);
        P::grow(&mut self.proof, &self.dag, &taken);
    }

    /// Adds those of `held` that `names` has and this part lacks. One whose parents are not among them waits, and
    /// proves nothing yet.
    pub(crate) fn follow<'n>(&mut self, held: &Dag<E>, names: impl IntoIterator<Item = &'n Hash>) {
        let new = names.into_iter().filter(|name| !self.dag.holds(name));
        let new = new.filter_map(|name| Some((*name, held.get(name)?.clone())));
        let new = new.collect();
        self.grow(new);
    }
}

/// What says that `key` signs for `actor` in the store whose genesis has the name `genesis`.
pub(crate) fn speaks_for<E: Schema>(genesis: Hash, actor: &Actor, key: &PublicKey) -> Envelope<E> {
    Envelope::KeyAdded(KeyAdded {
        genesis,
        actor: actor.clone(),
        key: key.clone(),
    })
}

/// Adds `keys` to the store that `genesis` begins. Nobody has signed it: whoever says it does.
#[must_use]
pub fn added<E: Schema>(genesis: &Genesis, keys: &[(Actor, PublicKey)]) -> Vec<Envelope<E>> {
    let genesis = seal_hash(&Envelope::<E>::Genesis(genesis.clone()));
    let added = keys.iter();
    added
        .map(|(actor, key)| speaks_for(genesis, actor, key))
        .collect()
}

/// `objects`, and the signature of each by `root`.
#[must_use]
pub fn signed_by<E: Schema>(root: &Secret, objects: Vec<Envelope<E>>) -> Vec<Envelope<E>> {
    let signed = objects.into_iter().flat_map(|object| {
        let signature = Envelope::Signed(root.sign(&seal_hash(&object)));
        [object, signature]
    });
    signed.collect()
}
