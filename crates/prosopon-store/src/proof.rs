//! Who proves whose a write is: the first of the two choices of a [`Shelf`](crate::shelf::Shelf).

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use prodrome::dag::Dag;
use prodrome::event::{Actor, Envelope, Hash, seal_hash};
use prodrome::genesis::Genesis;
use prodrome::literal::ProdromeError;
use prodrome::schema::Schema;
use prodrome::sign::{Checks, KeyAdded, Proof, PublicKey, Registrar, Secret};
use prodrome::snapshot::{Attestation, attest};

use crate::objects::Objects;
use crate::run::Run;

/// How many checked signatures a shelf remembers.
const CHECKS: usize = 1 << 16;

/// How many tips a shelf writes over. A report has a name of 64 characters for each tip, and the signature of a change
/// that was replaced stays a tip, because no change may rest on it.
const TIPS: usize = 32;

/// Who proves whose a write is.
pub trait Proves: Sized + 'static {
    /// What a writer proves their writes with.
    type Key: Clone;
    /// What some objects prove.
    type Proof: Clone;
    /// Who brings a letter to a store of record, as its host knows them.
    type Sender;
    /// Who stands behind a write, as a judge is told.
    type By;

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

    /// Adds to `objects` what proves `change`, a write of its writer.
    ///
    /// # Errors
    /// `objects` does not hold `change`.
    fn prove<E: Schema>(objects: &mut Objects<E, Self>, change: &Hash)
    -> Result<(), ProdromeError>;
}

/// The server knows who is signed in, so a write has its actor's name and no proof.
pub enum Session {}

impl Proves for Session {
    type Key = ();
    type Proof = ();
    /// The person who is signed in.
    type Sender = Actor;
    /// The person who was signed in where the write arrived. A page gives back the writes of others too, so the actor
    /// that the write names can be another.
    type By = Actor;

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

    fn prove<E: Schema>(_: &mut Objects<E, Self>, _: &Hash) -> Result<(), ProdromeError> {
        Ok(())
    }
}

/// A key signs each write, and a root says whose the key is.
pub enum Signed {}

/// The key of a person's program, and the roots it trusts.
#[derive(Clone)]
pub struct Keys {
    /// It signs the writes and the reports, so the two have one signer.
    pub secret: Secret,
    /// The key that proves that `secret` is the actor's.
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
    type Proof = Proofs;
    /// The letter's writes are signed, so who brings it says nothing.
    type Sender = ();
    /// The key that signed it for its actor.
    type By = PublicKey;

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

    /// A signature. A writer who trusts their own key also says whose key it is, the first time. Where the history has
    /// more than `TIPS` tips then, a snapshot covers them.
    fn prove<E: Schema>(
        objects: &mut Objects<E, Self>,
        change: &Hash,
    ) -> Result<(), ProdromeError> {
        let Writer { actor, key, .. } = objects.writer().clone();
        let signed = key.secret.sign_whole(objects.history(), change)?;
        objects.hold(Envelope::Signed(signed));
        let own = key.secret.public();
        if own == key.root && !objects.proves(change) {
            for object in vouched(*objects.genesis(), &key.secret, &[(actor, own)]) {
                objects.hold(object);
            }
        }
        if objects.history().tips().len() > TIPS
            && let Attestation::Fresh(snapshot) = attest(objects.history(), *objects.genesis())?
        {
            objects.hold(Envelope::Snapshot(snapshot));
        }
        Ok(())
    }
}

/// The person who writes, and how this program speaks for them.
pub struct Writer<P: Proves> {
    pub run: Run,
    pub actor: Actor,
    pub key: P::Key,
    /// The wall clock, in ms since 1970, when the page's clock read zero.
    pub epoch: u64,
}

impl Writer<Session> {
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

// By hand: a derive would ask the marker `P` itself to be `Clone`.
impl<P: Proves> Clone for Writer<P> {
    fn clone(&self) -> Self {
        Self {
            run: self.run,
            actor: self.actor.clone(),
            key: self.key.clone(),
            epoch: self.epoch,
        }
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

/// Adds `keys`, signed by `root`.
///
/// Each key is one addition to the store that `genesis` begins, with the root's signature of it.
#[must_use]
pub fn added<E: Schema>(
    genesis: &Genesis,
    root: &Secret,
    keys: &[(Actor, PublicKey)],
) -> Vec<Envelope<E>> {
    vouched(
        seal_hash(&Envelope::<E>::Genesis(genesis.clone())),
        root,
        keys,
    )
}

/// [`added`], for the store whose genesis has this name.
pub(crate) fn vouched<E: Schema>(
    genesis: Hash,
    root: &Secret,
    keys: &[(Actor, PublicKey)],
) -> Vec<Envelope<E>> {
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
