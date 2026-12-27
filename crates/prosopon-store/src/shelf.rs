//! A Prodrome store as a page's tab holds it.
//!
//! It is one shelf with two choices, and each is a type: `P` says who proves whose a write is ([`Session`], [`Signed`]),
//! and `O` who else holds the store and whether they judge ([`Server`](crate::server::Server),
//! [`People`](crate::people::People)). A page is written in the same way over each of them. [`Believes`] says which
//! pairs there are.

use std::collections::{BTreeMap, BTreeSet};
use std::marker::PhantomData;

use prodrome::dag::Dag;
use prodrome::event::{Envelope, Hash};
use prodrome::exchange::Peer;
use prodrome::literal::Datetime;
use prodrome::schema::Schema;
use prodrome::sign::Secret;
use prosopon::kept::{Given, Line, Root, Thing};
use viewtree::Whose;
use viewtree::replica::{Folds, Heads, Joined, Own, Store};
use viewtree::state::{Holder, Kept, ObjectKey, Part, Said, Standing};

use crate::objects::{History, Objects, Written};
use crate::proof::{Proven, Proves, Session, Signed, Writer, signed};

/// A shared part whose events are written in a Prodrome schema.
pub trait Recorded: Part {
    type Kind: Schema;
    /// The print of `event`, made by `actor` at `at`.
    ///
    /// # Errors
    /// The event has no honest print.
    fn print(event: &Self::Event, at: Datetime, actor: &str) -> Result<String, String>;
    /// The event that `recorded` is the print of: `event(print(e))` is `e`. It is `None` for a record of the schema
    /// that no event of this part prints.
    fn event(recorded: &Self::Kind) -> Option<Self::Event>;
}

/// A part the tab computes from a store of `R`'s schema: `f` over the history.
pub trait Folded<R: Recorded, P: Proves = Session>: Part<Event = R::Event> {
    /// # Errors
    /// The history has no honest reading.
    fn read(history: &History<'_, R::Kind, P>) -> Result<Self::Value, String>;
}

/// What one end of a store has said that it holds.
#[derive(Clone)]
pub struct Told {
    pub(crate) peer: Peer,
    /// The names of `peer` that the device has.
    kept: BTreeSet<Hash>,
}

impl Told {
    pub(crate) fn new(peer: Peer) -> Self {
        Self {
            peer,
            kept: BTreeSet::new(),
        }
    }
}

/// Whom an answer is from.
pub enum Heard<'a, T> {
    Device(&'a Line),
    Other(&'a T),
}

/// Who else holds a store whose writes `P` proves, and what they say of it.
///
/// Nobody judges among [`People`](crate::people::People), so a write that nothing proves would be anybody's:
///
/// ```compile_fail,E0277
/// # use prosopon_store::{people::People, proof::Session, shelf::Believes};
/// fn pair<P: prosopon_store::proof::Proves, O: Believes<P>>() {}
/// pair::<Session, People>();
/// ```
pub trait Believes<P: Proves>: Clone {
    type Letter: Clone + PartialEq;
    type Answer: Clone;
    /// An answer that is not the device's.
    type Theirs;

    /// The holders that are believed, by name.
    fn holders(&self) -> impl Iterator<Item = (String, &Told)>;

    fn holder(&mut self, name: &str) -> Option<&mut Told>;

    /// What each holder is to be given. `device` gives what the device lacks.
    ///
    /// # Errors
    /// The history has no honest reading.
    fn letters<E: Schema>(
        &self,
        objects: &Objects<E, P>,
        device: impl FnOnce() -> Vec<Given>,
    ) -> Result<BTreeMap<Holder, Self::Letter>, String>;

    fn gives(letter: &Self::Letter) -> bool;

    fn heard<'a>(from: &Holder, answer: &'a Self::Answer) -> Heard<'a, Self::Theirs>;

    /// Runs `change`. A letter that says something else after it is a later one.
    ///
    /// # Errors
    /// The history has no honest reading.
    fn change<E: Schema>(
        &mut self,
        objects: &mut Objects<E, P>,
        change: impl FnOnce(&mut Self, &mut Objects<E, P>),
    ) -> Result<(), String>;

    /// # Errors
    /// The answer has no honest reading.
    fn join<E: Schema>(
        &mut self,
        objects: &mut Objects<E, P>,
        from: &Holder,
        answer: &Self::Theirs,
    ) -> Result<Joined, String>;
}

/// What a device keeps for a shelf is a set of texts. An object is its print, and a note is what a holder said. No
/// print begins as a note does, because a print is a constructor and its fields.
enum Note {
    /// `has <holder> <names>`: the names that the holder has reported.
    Has(String, BTreeSet<Hash>),
    /// `no <name> <words>`: the object is refused in these words.
    No(Hash, String),
}

impl Note {
    fn thing(&self) -> Thing {
        match self {
            Self::Has(by, names) => {
                let names = names.iter().copied().map(Hash::to_hex);
                let words: Vec<String> = ["has".to_owned(), by.clone()]
                    .into_iter()
                    .chain(names)
                    .collect();
                words.join(" ").into()
            }
            Self::No(name, words) => format!("no {} {words}", name.to_hex()).into(),
        }
    }

    fn read(thing: &Thing) -> Option<Self> {
        let (kind, rest) = thing.text().ok()?.split_once(' ')?;
        match kind {
            "has" => {
                let mut words = rest.split(' ');
                let by = words.next()?.to_owned();
                let names = words.map(Hash::new).collect::<Result<_, _>>().ok()?;
                Some(Self::Has(by, names))
            }
            "no" => {
                let (name, words) = rest.split_once(' ')?;
                Some(Self::No(Hash::new(name).ok()?, words.to_owned()))
            }
            _ => None,
        }
    }
}

/// What `name` is about: the object that it signs, or itself.
pub(crate) fn object<'a, E: Schema>(held: &'a Dag<E>, name: &'a Hash) -> &'a Hash {
    match held.get(name) {
        Some(Envelope::Signed(signed)) => &signed.object,
        _ => name,
    }
}

/// A store in a tab: the objects it holds, and which of them each holder has.
pub struct Shelf<R: Recorded, P: Proves, O> {
    objects: Objects<R::Kind, P>,
    /// The names of the texts that the device has.
    kept: BTreeSet<Hash>,
    others: O,
    /// The objects held that each of `others` has reached.
    have: BTreeMap<String, Proven<R::Kind, P>>,
    part: PhantomData<fn() -> R>,
}

// By hand: a derive would ask the markers `R` and `P` themselves to be `Clone`.
impl<R: Recorded, P: Proves, O: Clone> Clone for Shelf<R, P, O> {
    fn clone(&self) -> Self {
        Self {
            objects: self.objects.clone(),
            kept: self.kept.clone(),
            others: self.others.clone(),
            have: self.have.clone(),
            part: PhantomData,
        }
    }
}

impl<R: Recorded, P: Proves, O: Believes<P>> Shelf<R, P, O> {
    pub(crate) fn of(objects: Objects<R::Kind, P>, others: O) -> Self {
        let mut shelf = Self {
            kept: BTreeSet::new(),
            objects,
            others,
            have: BTreeMap::new(),
            part: PhantomData,
        };
        shelf.follow();
        shelf
    }

    pub(crate) fn writer(&self) -> &Writer<P::Key> {
        self.objects.writer()
    }

    /// The history: what is held, without what was refused and what rests on it.
    #[must_use]
    pub fn read(&self) -> History<'_, R::Kind, P> {
        self.objects.read()
    }

    /// Brings each holder's part up to what the holder has.
    fn follow(&mut self) {
        let held = self.objects.held();
        for (name, told) in self.others.holders() {
            // A history with no order has no reach, and a fold refuses it when it asks for the order.
            if let Ok(reached) = told.peer.reached(held) {
                let none = || self.objects.none().clone();
                let part = self.have.entry(name).or_insert_with(none);
                part.follow(held, reached.iter());
            }
        }
    }

    pub(crate) fn hear(&mut self, from: &Holder, answer: &O::Theirs) -> Result<Joined, String> {
        let joined = self.others.join(&mut self.objects, from, answer)?;
        self.follow();
        Ok(joined)
    }

    fn device(&mut self, line: &Line) -> Result<Joined, String> {
        match line {
            Line::Opened { things } | Line::Heard { things } => {
                self.others.change(&mut self.objects, |others, objects| {
                    let mut refused = BTreeMap::new();
                    for note in things.iter().filter_map(Note::read) {
                        match note {
                            Note::Has(by, names) => {
                                if let Some(told) = others.holder(&by) {
                                    told.peer.extend(names);
                                }
                            }
                            Note::No(name, words) => {
                                refused.insert(name, words);
                            }
                        }
                    }
                    objects.restore(things.iter().map(Thing::bytes), refused);
                })?;
                self.keep(things);
                Ok(Joined::Brought)
            }
            Line::Took { things } => {
                self.keep(things);
                Ok(Joined::Took)
            }
            Line::Signed { things } => {
                self.others.change(&mut self.objects, |_, objects| {
                    objects.take(things.iter().map(Thing::bytes), BTreeMap::new());
                })?;
                self.follow();
                Ok(Joined::Brought)
            }
        }
    }

    fn keep(&mut self, things: &[Thing]) {
        for thing in things {
            match Note::read(thing) {
                Some(Note::Has(by, names)) => {
                    if let Some(told) = self.others.holder(&by) {
                        told.kept.extend(names);
                    }
                }
                Some(Note::No(..)) | None => {
                    self.kept.insert(Hash::of_bytes(thing.bytes()));
                }
            }
        }
        self.follow();
    }

    /// What the device has not reported, and what its key is to sign. The first are the texts of the objects, and what
    /// each holder said of them.
    fn asks(&self) -> Vec<Given> {
        let held = self.objects.held();
        let names = held.objects().keys();
        let texts = names
            .filter(|name| !self.kept.contains(name))
            .filter_map(|name| Some(Root::of(self.whose(name), held.print(name)?.into())));
        let reports = self.others.holders().filter_map(|(by, told)| {
            let new = told.peer.names() - &told.kept;
            (!new.is_empty()).then(|| Note::Has(by, new).thing())
        });
        let refused = self.objects.refused().iter();
        let refused = refused.map(|(name, words)| Note::No(*name, words.clone()).thing());
        let refused = refused.filter(|note| !self.kept.contains(&Hash::of_bytes(note.bytes())));
        let notes = reports.chain(refused);
        let roots = texts.chain(notes.map(|note| Root::of(Whose::Outside, note)));
        let unsigned = self.objects.unsigned().map(Given::Unsigned);
        roots.map(Given::Root).chain(unsigned).collect()
    }

    /// The person's are their own writes, and the signatures of those.
    fn whose(&self, name: &Hash) -> Whose {
        let object = object(self.objects.held(), name);
        let event = self.objects.held().get(object).and_then(Envelope::event);
        if event.is_some_and(|event| self.objects.wrote(object, event)) {
            Whose::Person
        } else {
            Whose::Outside
        }
    }
}

impl<R: Recorded, O: Believes<Signed>> Shelf<R, Signed, O> {
    /// Signs with `secret` what this shelf gives its device to sign, in a program that has the secret itself.
    ///
    /// # Errors
    /// Those of [`signed`], and the history has no honest reading.
    pub fn sign(&mut self, secret: &Secret) -> Result<(), String> {
        let unsigned = self.objects.unsigned();
        let things = unsigned.map(|unsigned| signed(&unsigned, secret));
        let things = things.collect::<Result<_, _>>()?;
        self.device(&Line::Signed { things })?;
        Ok(())
    }
}

/// The heads as a page names them: a shelf is one store.
pub(crate) fn named(names: impl IntoIterator<Item = Hash>) -> Heads {
    let names = names.into_iter().map(Hash::to_hex).collect();
    BTreeMap::from([("store".to_owned(), names)])
}

/// The names of `heads` that are hashes, which are all the shelf ever writes.
pub(crate) fn hashes(heads: &Heads) -> impl Iterator<Item = Hash> + '_ {
    heads
        .values()
        .flatten()
        .filter_map(|head| Hash::new(head.as_str()).ok())
}

fn keys(names: impl IntoIterator<Item = Hash>) -> BTreeSet<ObjectKey> {
    let names = names.into_iter().map(Hash::to_hex);
    names.map(ObjectKey).collect()
}

impl<R: Recorded, P: Proves, O: Believes<P>> Store for Shelf<R, P, O> {
    type Event = R::Event;
    type Letter = O::Letter;
    type Answer = O::Answer;

    fn seal(&mut self, event: &R::Event, at: u64, saw: &Heads) -> Result<ObjectKey, String> {
        let mut sealed = Err("nothing was written".to_owned());
        self.others.change(&mut self.objects, |_, objects| {
            sealed = objects.seal::<R>(event, at, hashes(saw));
        })?;
        Ok(ObjectKey(sealed?.to_hex()))
    }

    fn letters(&self) -> Result<BTreeMap<Holder, O::Letter>, String> {
        self.others.letters(&self.objects, || self.asks())
    }

    fn gives(letter: &O::Letter) -> bool {
        O::gives(letter)
    }

    fn join(&mut self, from: &Holder, answer: &O::Answer) -> Result<Joined, String> {
        match O::heard(from, answer) {
            Heard::Device(line) => self.device(line),
            Heard::Other(answer) => self.hear(from, answer),
        }
    }

    fn own(&self) -> Result<Vec<Own<R::Event>>, String> {
        let refused = self.objects.refusals();
        let key = &self.writer().key;
        let own = |Written { name, ms, event }: Written<'_, R::Kind>| {
            // A refusal takes a write out of the history, and not out of what a holder has said that it has.
            let said = |has: &Proven<R::Kind, P>| match refused.get(&name) {
                Some(words) => Said::Refused {
                    words: words.clone(),
                },
                None if has.proves(key, &name) => Said::Has,
                None => Said::NotYet,
            };
            let others = self.have.iter();
            Some(Own {
                key: ObjectKey(name.to_hex()),
                at: ms.saturating_sub(self.writer().epoch),
                event: R::event(event)?,
                standing: Standing {
                    // The device signs again what it has without a signature, so to have the write is enough.
                    device: if self.kept.contains(&name) {
                        Kept::Has
                    } else {
                        Kept::NotYet
                    },
                    others: others.map(|(by, has)| (by.clone(), said(has))).collect(),
                },
            })
        };
        let written = self.objects.written()?;
        Ok(written.into_iter().filter_map(own).collect())
    }

    fn heads(&self) -> Result<Heads, String> {
        Ok(named(self.objects.history().tips()))
    }

    fn history(&self, heads: &Heads) -> Result<BTreeSet<ObjectKey>, String> {
        Ok(keys(self.objects.history().closure(hashes(heads))))
    }
}

impl<R: Recorded, P: Proves, O: Believes<P>, F: Folded<R, P>> Folds<F> for Shelf<R, P, O> {
    fn fold(&self) -> Result<F::Value, String> {
        F::read(&self.read())
    }
}
