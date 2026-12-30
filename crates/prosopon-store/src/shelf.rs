//! A Prodrome store as a page's tab holds it.
//!
//! It is one shelf with two choices, and each is a type: `P` says who proves whose a write is ([`Session`], [`Signed`]),
//! and `O` who else holds the store and whether they judge ([`Server`](crate::server::Server),
//! [`People`](crate::people::People)). A page is written in the same way over each of them. [`Believes`] says which
//! pairs there are.

use std::collections::{BTreeMap, BTreeSet};
use std::marker::PhantomData;

use prodrome::dag::Dag;
use prodrome::event::{Envelope, Hash, parents_of};
use prodrome::exchange::Peer;
use prodrome::literal::Datetime;
use prodrome::schema::Schema;
use prodrome::sign::Secret;
use prosopon::kept::{Given, Line, Root, Thing};
use viewtree::Whose;
use viewtree::replica::{Answered, End, Folds, Heads, Joined, Over, Own, Since, Store};
use viewtree::state::{Holder, Kept, ObjectKey, Part, Said, Standing, Wait};

use crate::objects::{History, Objects, Written};
use crate::office::Record;
use crate::proof::{Proven, Proves, Session, Signed, Writer, signed};
use crate::server::named_words;
use crate::waits::{Held, Stage};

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
    /// The names of `peer` that the end reported only when it had more than it gave.
    part: BTreeSet<Hash>,
}

/// The names that the device has in its notes of each kind.
#[derive(Clone, Default)]
struct Keeps {
    has: BTreeSet<Hash>,
    part: BTreeSet<Hash>,
}

impl Told {
    pub(crate) fn new(peer: Peer) -> Self {
        Self {
            peer,
            part: BTreeSet::new(),
        }
    }

    /// The names of what this device held whole when the end reported them.
    pub(crate) fn whole(&self) -> BTreeSet<Hash> {
        self.peer.names() - &self.part
    }

    /// Whether the end told of more than its genesis, which every store has, when this device held all of it.
    pub(crate) fn said<E: Schema, P: Proves>(&self, objects: &Objects<E, P>) -> bool {
        self.whole().iter().any(|name| name != objects.genesis())
    }

    /// Whether the end has more than this device holds. An object is held with all that is beneath it.
    pub(crate) fn lacks<E: Schema, P: Proves>(&self, objects: &Objects<E, P>) -> bool {
        self.part
            .iter()
            .any(|name| objects.held().get(name).is_none())
    }

    /// The device kept that the end had `names` when it held all of it.
    fn kept_whole(&mut self, names: BTreeSet<Hash>) {
        self.part.retain(|name| !names.contains(name));
        self.peer.extend(names);
    }

    /// The device kept that the end had `names` and more than it gave.
    fn kept_part(&mut self, names: BTreeSet<Hash>) {
        self.part.extend(names.difference(&self.whole()));
        self.peer.extend(names);
    }

    /// The end reported `names` in one answer, after `held` took what the answer brought.
    pub(crate) fn reports<'a, E: Schema>(
        &mut self,
        names: impl Iterator<Item = &'a Hash>,
        held: &Dag<E>,
    ) {
        let (names, whole) = (names.copied().collect::<BTreeSet<_>>(), self.whole());
        if names.iter().all(|name| held.get(name).is_some()) {
            self.part.retain(|name| !names.contains(name));
        } else {
            self.part.extend(names.difference(&whole));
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
    fn change<E: Schema>(
        &mut self,
        objects: &mut Objects<E, P>,
        change: impl FnOnce(&mut Self, &mut Objects<E, P>),
    );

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
    /// `has <holder> <names>`: the names that the holder reported when the device had all that it had.
    Has(String, BTreeSet<Hash>),
    /// `part <holder> <names>`: those that it reported when the device had a part of it.
    Part(String, BTreeSet<Hash>),
    /// `no <name> <words>`: the object is refused in these words.
    No(Hash, String),
    /// `waits <ms> <names> <words>`: these writes wait together. It is the root of their texts.
    Waits(Wait, BTreeSet<Hash>),
}

impl Note {
    fn thing(&self) -> Thing {
        let reported = |kind: &str, by: &String, names: &BTreeSet<Hash>| {
            let names = names.iter().copied().map(Hash::to_hex);
            let words: Vec<String> = [kind.to_owned(), by.clone()]
                .into_iter()
                .chain(names)
                .collect();
            words.join(" ").into()
        };
        match self {
            Self::Has(by, names) => reported("has", by, names),
            Self::Part(by, names) => reported("part", by, names),
            Self::No(name, words) => format!("no {} {words}", name.to_hex()).into(),
            Self::Waits(Wait { words, ms }, writes) => {
                let writes: Vec<String> = writes.iter().copied().map(Hash::to_hex).collect();
                format!("waits {ms} {} {words}", writes.join(",")).into()
            }
        }
    }

    fn name(&self) -> Hash {
        Hash::of_bytes(self.thing().bytes())
    }

    fn read(thing: &Thing) -> Option<Self> {
        let (kind, rest) = thing.text().ok()?.split_once(' ')?;
        let reported = || {
            let mut words = rest.split(' ');
            let by = words.next()?.to_owned();
            Some((by, words.map(Hash::new).collect::<Result<_, _>>().ok()?))
        };
        match kind {
            "has" => reported().map(|(by, names)| Self::Has(by, names)),
            "part" => reported().map(|(by, names)| Self::Part(by, names)),
            "no" => {
                let (name, words) = rest.split_once(' ')?;
                Some(Self::No(Hash::new(name).ok()?, words.to_owned()))
            }
            "waits" => {
                let (ms, rest) = rest.split_once(' ')?;
                let (names, words) = rest.split_once(' ')?;
                let writes = names.split(',').map(Hash::new).collect::<Result<_, _>>();
                let (ms, words) = (ms.parse().ok()?, words.to_owned());
                Some(Self::Waits(Wait { words, ms }, writes.ok()?))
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
    /// What the device's notes say of each holder, by its name.
    keeps: BTreeMap<String, Keeps>,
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
            keeps: self.keeps.clone(),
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
            keeps: BTreeMap::new(),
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

    pub(crate) fn objects(&self) -> &Objects<R::Kind, P> {
        &self.objects
    }

    /// The objects held that the holder of this name ever reached.
    pub(crate) fn reached_by(&self, name: &str) -> &Proven<R::Kind, P> {
        self.have.get(name).unwrap_or(self.objects.none())
    }

    pub(crate) fn others(&self) -> &O {
        &self.others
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
                let mut came = BTreeSet::new();
                self.others.change(&mut self.objects, |others, objects| {
                    let mut refused = BTreeMap::new();
                    for note in things.iter().filter_map(Note::read) {
                        match note {
                            Note::Has(by, names) => {
                                if let Some(told) = others.holder(&by) {
                                    told.kept_whole(names);
                                }
                            }
                            Note::Part(by, names) => {
                                if let Some(told) = others.holder(&by) {
                                    told.kept_part(names);
                                }
                            }
                            Note::No(name, words) => {
                                refused.insert(name, words);
                            }
                            Note::Waits(wait, writes) => {
                                let mark = Note::Waits(wait.clone(), writes.clone()).name();
                                let stage = Stage::Open;
                                objects.wait(|waits| {
                                    waits.begin(
                                        mark,
                                        Held {
                                            wait,
                                            writes,
                                            stage,
                                        },
                                    );
                                });
                            }
                        }
                    }
                    came = objects.restore(things.iter().map(Thing::bytes), refused);
                });
                self.objects.printed(&came)?;
                self.keep(things);
                Ok(Joined::Brought)
            }
            Line::Took { things } => {
                self.keep(things);
                Ok(Joined::Took)
            }
            Line::Signed { things } => {
                let mut came = BTreeSet::new();
                self.others.change(&mut self.objects, |_, objects| {
                    came = objects.take(things.iter().map(Thing::bytes), BTreeMap::new());
                });
                self.objects.printed(&came)?;
                self.follow();
                Ok(Joined::Brought)
            }
            Line::Gone { names } => {
                let gone = names.iter().map(|name| Hash::new(name.to_hex()));
                let gone: BTreeSet<Hash> =
                    gone.collect::<Result<_, _>>().map_err(|e| e.to_string())?;
                self.kept.retain(|name| !gone.contains(name));
                self.others.change(&mut self.objects, |_, objects| {
                    objects.wait(|waits| waits.went(&gone));
                });
                Ok(Joined::Brought)
            }
        }
    }

    fn keep(&mut self, things: &[Thing]) {
        for thing in things {
            match Note::read(thing) {
                Some(Note::Has(by, names)) => {
                    self.keeps.entry(by).or_default().has.extend(names);
                }
                Some(Note::Part(by, names)) => {
                    self.keeps.entry(by).or_default().part.extend(names);
                }
                Some(Note::Waits(_, writes)) => {
                    // Also a mark that is over: a letter from before its end can put it back, and then it is replaced again.
                    self.kept.insert(Hash::of_bytes(thing.bytes()));
                    self.kept.extend(writes);
                }
                Some(Note::No(..)) | None => {
                    self.kept.insert(Hash::of_bytes(thing.bytes()));
                }
            }
        }
        self.follow();
    }

    fn root(&self, name: &Hash) -> Option<Root> {
        let text = self.objects.held().print(name)?;
        Some(Root::of(self.whose(name), text.into()))
    }

    /// The marks that the device is to keep, and the roots that it is to replace.
    fn ends(&self) -> Vec<Given> {
        let (held, waits) = (self.objects.held(), self.objects.waits());
        let (marked, lost) = (waits.marked(), held.above(waits.lost()));
        let own = |of: &Held| -> Vec<Root> {
            let writes = of.writes.iter();
            writes.filter_map(|name| self.root(name)).collect()
        };
        let of_marks = waits.iter().filter_map(|(mark, of)| {
            let gone = !of.writes.is_disjoint(&lost);
            let thing = Note::Waits(of.wait.clone(), of.writes.clone()).thing();
            if !self.kept.contains(mark) {
                let keeps = !gone && matches!(of.stage, Stage::Open | Stage::Asked(End::Out));
                return keeps.then(|| {
                    Given::Root(Root {
                        rests: own(of).into_iter().map(|root| root.thing).collect(),
                        ..Root::of(Whose::Person, thing)
                    })
                });
            }
            let by = match (gone, of.stage) {
                (true, Stage::Open | Stage::Asked(_) | Stage::Ended(_))
                | (false, Stage::Asked(End::Back) | Stage::Ended(End::Back)) => Vec::new(),
                (false, Stage::Open) => return None,
                (false, Stage::Asked(End::Out) | Stage::Ended(End::Out)) => {
                    // A write goes out after those that it rests on, so while one of these can be taken back it waits too.
                    let rests = held.closure(of.writes.iter().copied());
                    let mut others = marked.difference(&of.writes);
                    if others.any(|name| rests.contains(name)) {
                        return None;
                    }
                    own(of)
                }
            };
            let root = thing.name();
            Some(Given::Replace { root, by })
        });
        let over = lost.difference(&marked);
        let over = over.filter(|name| self.kept.contains(name));
        let over = over.filter_map(|name| {
            let (root, by) = (self.root(name)?.thing.name(), Vec::new());
            Some(Given::Replace { root, by })
        });
        of_marks.chain(over).collect()
    }

    /// What the device has not reported, what it is to end, and what its key is to sign. The first are the texts of the
    /// objects, and what each holder said of them.
    fn asks(&self) -> Vec<Given> {
        let held = self.objects.held();
        let waits = self.objects.waits();
        let (marked, lost) = (waits.marked(), held.above(waits.lost()));
        let names = held.objects().keys();
        let texts = names
            .filter(|name| {
                ![&self.kept, &marked, &lost]
                    .iter()
                    .any(|of| of.contains(name))
            })
            .filter_map(|name| self.root(name));
        let reports = self.others.holders().flat_map(|(by, told)| {
            let (mut has, mut part) = (told.whole(), told.part.clone());
            if let Some(keeps) = self.keeps.get(&by) {
                has.retain(|name| !keeps.has.contains(name));
                part.retain(|name| !keeps.part.contains(name));
            }
            let has = (!has.is_empty()).then(|| Note::Has(by.clone(), has));
            let part = (!part.is_empty()).then_some(Note::Part(by, part));
            has.into_iter().chain(part).map(|note| note.thing())
        });
        let refused = self.objects.refused().iter();
        let refused = refused.map(|(name, words)| Note::No(*name, words.clone()).thing());
        let refused = refused.filter(|note| !self.kept.contains(&Hash::of_bytes(note.bytes())));
        let notes = reports.chain(refused);
        let roots = texts.chain(notes.map(|note| Root::of(Whose::Outside, note)));
        let unsigned = self.objects.unsigned().into_iter().map(Given::Unsigned);
        let roots = roots.map(Given::Root).chain(self.ends());
        roots.chain(unsigned).collect()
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

/// What a store that another program kept on this device comes to. The host has the device keep the roots in one letter,
/// and may delete the other store when they are kept and nothing of it that is worth something was left.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CameIn {
    /// All of it.
    All(Vec<Root>),
    /// `left` are the texts that did not come in: they do not read, are of another store, are writes of another actor
    /// that nobody signed, or rest on what is not there.
    /// There is one at least.
    Part {
        roots: Vec<Root>,
        left: BTreeSet<String>,
    },
}

impl<R: Recorded, P: Proves, O: Believes<P>> Shelf<R, P, O> {
    /// What this shelf would have its device keep if it held `record` too. The record is this person's own: they say
    /// each write of theirs in it that nobody signed.
    ///
    /// # Errors
    /// A name in the record is not a name.
    pub fn comes_in(&self, record: &Record) -> Result<CameIn, String> {
        let mut with = self.clone();
        let refused = named_words(&record.refused)?;
        let texts = record.prints.iter().map(String::as_str);
        with.others.change(&mut with.objects, |_, objects| {
            objects.restore_whole(texts, refused);
        });
        let vocabulary = with.objects.vocabulary();
        let history = with.objects.held().objects();
        let came = |text: &String| {
            let read = Dag::<R::Kind>::from_texts(vocabulary, [text.as_str()]);
            read.held().any(|(name, _)| history.contains_key(name))
        };
        let left = record.prints.iter().filter(|text| !came(text)).cloned();
        let left: BTreeSet<String> = left.collect();
        let roots = with.asks().into_iter().filter_map(|given| match given {
            Given::Root(root) => Some(root),
            Given::Unsigned(_) | Given::Replace { .. } => None,
        });
        let roots = roots.collect();
        Ok(if left.is_empty() {
            CameIn::All(roots)
        } else {
            CameIn::Part { roots, left }
        })
    }
}

impl<R: Recorded, O: Believes<Signed>> Shelf<R, Signed, O> {
    /// Signs with `secret` what this shelf gives its device to sign, in a program that has the secret itself.
    ///
    /// # Errors
    /// Those of [`signed`], and a signature has no print.
    pub fn sign(&mut self, secret: &Secret) -> Result<(), String> {
        let unsigned = self.objects.unsigned().into_iter();
        let things = unsigned.map(|unsigned| signed(&unsigned, secret));
        let things = things.collect::<Result<_, _>>()?;
        self.device(&Line::Signed { things })?;
        Ok(())
    }
}

/// The heads as a page names them: a shelf is one store.
pub(crate) fn named(names: impl IntoIterator<Item = Hash>) -> Heads {
    let names = names.into_iter().map(|name| key_of(name).0).collect();
    BTreeMap::from([("store".to_owned(), names)])
}

/// The text of [`Hash::to_hex`]. A page is given the names of all that its person wrote at each step, and `to_hex` goes
/// through a formatter for each byte.
fn key_of(name: Hash) -> ObjectKey {
    let digit = |half: u8| char::from(b"0123456789abcdef"[usize::from(half)]);
    let bytes = name.to_digest().into_iter();
    ObjectKey(
        bytes
            .flat_map(|byte| [digit(byte >> 4), digit(byte & 15)])
            .collect(),
    )
}

/// The names of `heads` that are hashes, which are all the shelf ever writes.
pub(crate) fn hashes(heads: &Heads) -> impl Iterator<Item = Hash> + '_ {
    heads
        .values()
        .flatten()
        .filter_map(|head| Hash::new(head.as_str()).ok())
}

/// What a write gets where a head that it names is not in the history that the shelf holds.
const LACKS: &str = "Nothing was written: part of what this was made over is not in this page's history. Reload the page.";

impl<R: Recorded, P: Proves, O: Believes<P>> Shelf<R, P, O> {
    /// The names of the history that a write is made over.
    fn saw(&self, over: Over<'_>) -> Result<BTreeSet<Hash>, String> {
        match over {
            Over::Screen(heads) => Ok(hashes(heads).collect()),
            Over::Named(heads) => {
                let history = self.objects.history();
                let held = |head: &String| {
                    let name = Hash::new(head.as_str()).ok()?;
                    history.get(&name).map(|_| name)
                };
                let names = heads.values().flatten();
                names
                    .map(|head| held(head).ok_or_else(|| LACKS.to_owned()))
                    .collect()
            }
        }
    }
}

impl<R: Recorded, P: Proves, O> Shelf<R, P, O> {
    /// The waits that the person can still end: nothing has ended them, and every write of theirs is in the history.
    fn open_waits(&self) -> impl Iterator<Item = (ObjectKey, &Held)> {
        let history = self.objects.history();
        let waits = self.objects.waits().iter().filter(move |(_, held)| {
            let here = held.writes.iter().all(|name| history.get(name).is_some());
            held.stage == Stage::Open && here
        });
        waits.map(|(mark, held)| (key_of(*mark), held))
    }
}

impl<R: Recorded, P: Proves, O: Believes<P>> Store for Shelf<R, P, O> {
    type Event = R::Event;
    type Letter = O::Letter;
    type Answer = O::Answer;

    fn seal(&mut self, event: &R::Event, at: u64, over: Over<'_>) -> Result<ObjectKey, String> {
        let saw = self.saw(over)?;
        let mut sealed = Err("nothing was written".to_owned());
        self.others.change(&mut self.objects, |_, objects| {
            sealed = objects.seal::<R>(event, at, saw);
        });
        Ok(key_of(sealed?))
    }

    fn hold(
        &mut self,
        events: &[R::Event],
        at: u64,
        over: Over<'_>,
        wait: &Wait,
    ) -> Result<ObjectKey, String> {
        let saw = self.saw(over)?;
        let mark = |writes: &BTreeSet<Hash>| Note::Waits(wait.clone(), writes.clone()).name();
        let mut held = Err("nothing was written".to_owned());
        self.others.change(&mut self.objects, |_, objects| {
            held = objects.seal_held::<R>(events, at, &saw, wait, mark);
        });
        Ok(key_of(held?))
    }

    fn waits(&self) -> Vec<(ObjectKey, Wait)> {
        let waits = self.open_waits();
        waits
            .map(|(mark, held)| (mark, held.wait.clone()))
            .collect()
    }

    fn end(&mut self, wait: &ObjectKey, end: End) -> Result<(), String> {
        let mark = Hash::new(wait.0.as_str()).map_err(|e| e.to_string())?;
        self.others.change(&mut self.objects, |_, objects| {
            objects.wait(|waits| waits.ask(&mark, end));
        });
        Ok(())
    }

    fn alone(&mut self) -> Result<(), String> {
        let kept = &self.kept;
        self.others.change(&mut self.objects, |_, objects| {
            objects.wait(|waits| waits.alone(kept));
        });
        Ok(())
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
        let (history, open) = (self.objects.history(), self.objects.open());
        let key = &self.writer().key;
        // The device cannot read a write back without what the write rests on. Every program makes the genesis again.
        let (held, genesis) = (self.objects.held(), self.objects.genesis());
        let lacks = held.objects().keys();
        let lacks = lacks.filter(|name| *name != genesis && !self.kept.contains(name));
        let lacks = held.above(lacks.copied());
        let waits = self.open_waits();
        let waits = waits.flat_map(|(mark, held)| {
            let writes = held.writes.iter();
            writes.map(move |name| (*name, mark.clone()))
        });
        let waits: BTreeMap<Hash, ObjectKey> = waits.collect();
        let own = |Written { name, ms, event }: Written<'_, R::Kind>| {
            // A refusal takes a write out of the history, and not out of what a holder has said that it has.
            let said = |has: &Proven<R::Kind, P>| match refused.get(&name) {
                Some(words) => Said::Refused {
                    words: words.clone(),
                },
                None if has.proves(key, &name) => Said::Has,
                None if open.get(&name).is_none() => Said::Waits,
                None => Said::NotYet,
            };
            let others = self.have.iter();
            Some(Own {
                key: key_of(name),
                at: ms.saturating_sub(self.writer().epoch),
                event: R::event(event)?,
                standing: Standing {
                    // The device signs again what it has without a signature, so to have the write is enough.
                    device: if lacks.contains(&name) {
                        Kept::NotYet
                    } else {
                        Kept::Has
                    },
                    others: others.map(|(by, has)| (by.clone(), said(has))).collect(),
                },
                wait: waits.get(&name).cloned(),
            })
        };
        let written = self.objects.written()?;
        // What was taken back was never written.
        let written = written.into_iter().filter(|Written { name, .. }| {
            history.get(name).is_some() || refused.contains_key(name)
        });
        Ok(written.filter_map(own).collect())
    }

    fn heads(&self) -> Result<Heads, String> {
        Ok(named(self.objects.history().tips()))
    }

    fn under(
        &self,
        heads: &Heads,
        names: &BTreeSet<ObjectKey>,
    ) -> Result<BTreeSet<ObjectKey>, String> {
        let under = self.objects.history().closure(hashes(heads));
        let holds = |name: &&ObjectKey| Hash::new(&name.0).is_ok_and(|name| under.contains(&name));
        Ok(names.iter().filter(holds).cloned().collect())
    }

    fn since(&self, old: &Heads, new: &Heads) -> Result<Since<R::Event>, String> {
        let history = self.objects.history();
        let (was, is) = (history.closure(hashes(old)), history.closure(hashes(new)));
        // A part of the store holds the last objects of what it is told of, and not always what is beneath them.
        let held = |name: &Hash| history.get(name).is_some();
        if !hashes(old).all(|name| is.contains(&name)) || !is.difference(&was).all(held) {
            return Ok(Since::Unknown);
        }
        let event = |name: &Hash| history.get(name).and_then(Envelope::event);
        let fresh = history
            .order_among(&is.difference(&was).collect())
            .map_err(|e| e.to_string())?;
        // A fold passes over a write that does not count, and a key that comes or goes can change what an older write says.
        let adds = |name: &Hash| match history.get(name) {
            Some(Envelope::Genesis(_) | Envelope::Snapshot(_)) => true,
            Some(Envelope::Signed(signed)) => !was.contains(&signed.object),
            Some(Envelope::KeyAdded(_) | Envelope::KeyRevoked(_)) | None => false,
            Some(Envelope::Change(_) | Envelope::Sealed { .. } | Envelope::Woven { .. }) => {
                self.objects.counts(name)
            }
        };
        if !fresh.iter().all(adds) {
            return Ok(Since::Unknown);
        }
        // Of each entity that has a new event: its events that no later one of its own names as a parent.
        let mut last: BTreeMap<&<R::Kind as Schema>::Key, BTreeSet<Hash>> = fresh
            .iter()
            .filter_map(|name| Some((event(name)?.key(), BTreeSet::new())))
            .collect();
        let mut named: BTreeSet<Hash> = BTreeSet::new();
        for name in &was {
            let Some(object) = history.get(name) else {
                continue;
            };
            if let Some(last) = object.event().and_then(|event| last.get_mut(event.key())) {
                last.insert(*name);
                named.extend(parents_of(object));
            }
        }
        for last in last.values_mut() {
            last.retain(|name| !named.contains(name));
        }
        let (mut events, mut apart) = (Vec::new(), false);
        for name in fresh {
            let Some(written) = event(&name) else {
                continue;
            };
            let Some(said) = R::event(written) else {
                return Ok(Since::Unknown);
            };
            let last = last.entry(written.key()).or_default();
            let parents: BTreeSet<Hash> = history
                .get(&name)
                .map(parents_of)
                .into_iter()
                .flatten()
                .collect();
            apart |= !last.is_subset(&parents) && !last.is_subset(&history.closure([name]));
            last.retain(|name| !parents.contains(name));
            last.insert(name);
            events.push(said);
        }
        Ok(if apart {
            Since::Apart(events)
        } else {
            Since::Over(events)
        })
    }
}

impl<R: Recorded, P: Proves, O: Believes<P>, F: Folded<R, P>> Folds<F> for Shelf<R, P, O> {
    fn fold(&self) -> Result<Option<Answered<F::Value>>, String> {
        let objects = &self.objects;
        let told = || self.others.holders().map(|(_, told)| told);
        let read = |history: &History<'_, R::Kind, P>| {
            Ok(Some(Answered {
                heads: named(history.dag().tips()),
                value: F::read(history)?,
            }))
        };
        if !told().any(|told| told.lacks(objects)) {
            return read(&self.read());
        }
        if !told().any(|told| told.said(objects)) {
            return Ok(None);
        }
        let history = objects.history();
        let whole = history.closure(told().flat_map(Told::whole));
        let mut part = objects.none().clone();
        part.follow(history, whole.iter());
        read(&objects.over(part.dag()))
    }
}
