//! The programs of other people, each a holder that keeps what it wants and judges nothing, as the end that a
//! [`Shelf`](crate::shelf::Shelf) believes. A write counts where a key that the reader trusts proves it.

use std::collections::{BTreeMap, BTreeSet};

use prodrome::dag::Dag;
use prodrome::event::{Envelope, Hash, seal_hash};
use prodrome::exchange::{Letter, Peer, Place, Report, SignedReport};
use prodrome::genesis::Genesis;
use prodrome::literal::ProdromeError;
use prodrome::schema::Schema;
use prodrome::sign::{PublicKey, Secret};
use prosopon::kept::{Given, Line, Thing};
use viewtree::replica::{Joined, Store as _};
use viewtree::state::Holder;

use crate::objects::Objects;
use crate::proof::{Keys, Signed, Writer, signed, told};
use crate::run::Run;
use crate::shelf::{Believes, Heard, Keeps, Recorded, Shelf, Told, object};

/// Another person's program, as a holder of the store.
#[must_use]
pub fn person(key: &PublicKey) -> Holder {
    Holder::Other(key.as_str().to_owned())
}

/// What this program and another one have told each other, beside the names that the other one reported.
#[derive(Clone)]
struct Exchange {
    told: Told,
    carried: Carried,
    /// The number of this program's last letter when the other one last began. A line that opened again gives no word
    /// about a letter from before, so the number needs no run beside it.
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
    fn new(run: Hash) -> Self {
        Self {
            told: Told::new(Peer::new(run, [])),
            carried: Carried::Nothing,
            after: 0,
        }
    }

    fn hear(&mut self, report: Report) {
        let now = self.told.peer.pass().at;
        match (&report, &self.carried) {
            // Its writer can have lost what was on its way.
            (Report::Begin { .. }, Carried::Since { .. }) => {
                self.carried = Carried::again();
                self.after = now;
            }
            (Report::Begin { .. }, Carried::Nothing) => self.after = now,
            (Report::Answer { .. }, _) => {}
        }
        self.told.peer.hear(report);
    }

    /// What the other program lacks and what it was not told, less what the line has carried: none when that is nothing.
    /// Each letter that is carried says a new name or brings a new object, so an exchange ends.
    fn letter<E: Schema>(
        &self,
        held: &Dag<E>,
        limit: usize,
    ) -> Result<Option<Letter>, ProdromeError> {
        let mut peer = self.told.peer.clone();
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

/// The letter that has names for prints, with the prints of those names up to `limit` bytes in total, and one object at least.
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
    // A reader takes nothing that nobody signed, so an object and its signatures go in one letter.
    let prints: Vec<(&Hash, String)> = prints.collect();
    let together = prints.chunk_by(|(one, _), (next, _)| object(held, one) == object(held, next));
    let mut bytes = 0;
    let fits = together.enumerate().take_while(|(n, carried)| {
        bytes += carried.iter().map(|(_, print)| print.len()).sum::<usize>();
        *n == 0 || bytes <= limit
    });
    let fits = fits.flat_map(|(_, carried)| carried.iter().cloned());
    let (sent, prints): (Vec<&Hash>, Vec<String>) = fits.unzip();
    let mut carried = held.reach()?;
    carried.close(sent);
    let mut report = letter.report;
    let (Report::Begin { both, more, .. } | Report::Answer { both, more, .. }) = &mut report;
    more.extend(carried.tips().difference(both).copied());
    Ok(Letter { prints, report })
}

/// The programs that this one speaks to.
#[derive(Clone)]
pub struct People {
    run: Run,
    /// The most bytes of objects in one letter. A letter has one object at the least.
    limit: usize,
    /// How many strangers this run has met.
    met: u64,
    /// The programs whose reports are believed, by the keys that sign them.
    others: BTreeMap<PublicKey, Exchange>,
    strangers: BTreeMap<PublicKey, Stranger>,
}

impl People {
    /// Joins letters that came by the line to `by`. A letter that does not read is dropped alone. A report that is
    /// signed for another reader says nothing.
    fn open<E: Schema>(
        &mut self,
        objects: &mut Objects<E, Signed>,
        by: &Holder,
        letters: &[Thing],
    ) {
        let reader = objects.writer().key.key.clone();
        for letter in letters.iter().filter_map(letter) {
            objects.take(letter.prints, BTreeMap::new());
            if let Ok((key, report)) = letter.report.open(&reader) {
                let exchange = if let Some(other) = self.others.get_mut(&key) {
                    other
                } else {
                    let stranger = || {
                        self.met += 1;
                        let run = format!("{} {}", self.run.name(), self.met);
                        Stranger {
                            by: by.clone(),
                            exchange: Exchange::new(Hash::of_bytes(run.as_bytes())),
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
        let others = self.others.values_mut();
        let strangers = self.strangers.values_mut();
        for exchange in others.chain(strangers.map(|stranger| &mut stranger.exchange)) {
            exchange.told.peer.pass();
        }
    }

    /// The programs that are spoken to by the line to `by`.
    fn exchanges(&mut self, by: &Holder) -> impl Iterator<Item = (&PublicKey, &mut Exchange)> {
        let others = self.others.iter_mut();
        let others = others.filter(move |(key, _)| person(key) == *by);
        let strangers = self.strangers.iter_mut();
        let strangers = strangers.filter(move |(_, stranger)| stranger.by == *by);
        others.chain(strangers.map(|(key, stranger)| (key, &mut stranger.exchange)))
    }
}

fn words(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn letter(thing: &Thing) -> Option<Letter<SignedReport>> {
    Letter::parse(thing.text().ok()?).ok()
}

impl Believes<Signed> for People {
    /// What a holder is to be given and is not known to have. It is empty when there is nothing to say.
    type Letter = Vec<Given>;
    type Answer = Line;
    type Theirs = Line;

    fn holders(&self) -> impl Iterator<Item = (String, &Told)> {
        let others = self.others.iter();
        others.map(|(key, exchange)| (key.as_str().to_owned(), &exchange.told))
    }

    fn holder(&mut self, name: &str) -> Option<&mut Told> {
        let exchange = self.others.get_mut(&PublicKey::new(name).ok()?)?;
        Some(&mut exchange.told)
    }

    fn keeps(&mut self, name: &str) -> Option<&mut Keeps> {
        self.holder(name).map(|told| &mut told.keeps)
    }

    fn letters<E: Schema>(
        &self,
        objects: &Objects<E, Signed>,
        device: impl FnOnce() -> Vec<Given>,
    ) -> Result<BTreeMap<Holder, Vec<Given>>, String> {
        let mut letters: BTreeMap<Holder, Vec<Given>> = BTreeMap::new();
        let offered = objects.offered();
        let me = &objects.writer().key.key;
        letters.insert(Holder::Device, device());
        let others = self.others.iter();
        let others = others.map(|(key, exchange)| (person(key), key, exchange));
        let strangers = self.strangers.iter();
        let strangers =
            strangers.map(|(key, stranger)| (stranger.by.clone(), key, &stranger.exchange));
        for (by, key, exchange) in others.chain(strangers) {
            let letter = exchange.letter(&offered, self.limit).map_err(words)?;
            let unsigned = letter.map(|letter| told(&letter.unsigned(me.clone(), key)));
            let letters = letters.entry(by).or_default();
            letters.extend(unsigned.map(Given::Unsigned));
        }
        Ok(letters)
    }

    fn gives(letter: &Vec<Given>) -> bool {
        !letter.is_empty()
    }

    fn heard<'a>(from: &Holder, answer: &'a Line) -> Heard<'a, Line> {
        match from {
            Holder::Device => Heard::Device(answer),
            Holder::Other(_) => Heard::Other(answer),
        }
    }

    /// A letter that is made from here on is a later one than each before.
    fn change<E: Schema>(
        &mut self,
        objects: &mut Objects<E, Signed>,
        change: impl FnOnce(&mut Self, &mut Objects<E, Signed>),
    ) -> Result<(), String> {
        self.pass();
        change(self, objects);
        Ok(())
    }

    fn join<E: Schema>(
        &mut self,
        objects: &mut Objects<E, Signed>,
        from: &Holder,
        answer: &Line,
    ) -> Result<Joined, String> {
        self.pass();
        match answer {
            Line::Opened { things } => {
                self.strangers.retain(|_, stranger| stranger.by != *from);
                for (_, exchange) in self.exchanges(from) {
                    exchange.carried = Carried::Nothing;
                }
                self.open(objects, from, things);
                Ok(Joined::Brought)
            }
            Line::Heard { things } => {
                self.open(objects, from, things);
                Ok(Joined::Brought)
            }
            Line::Took { things } => {
                for letter in things.iter().filter_map(letter) {
                    for (reader, exchange) in self.exchanges(from) {
                        if let Ok((_, report)) = letter.report.clone().open(reader) {
                            exchange.carried(report, &letter.prints);
                        }
                    }
                }
                Ok(Joined::Took)
            }
            // Only the device signs for this person.
            Line::Signed { .. } => Ok(Joined::Took),
            // Only the device says what it holds no more.
            Line::Gone { .. } => Ok(Joined::Brought),
        }
    }
}

impl<R: Recorded> Shelf<R, Signed, People> {
    /// The store that `genesis` begins, as `writer` has it. `first` has the objects that every program of this person
    /// makes again. The writer says those that nobody signed. `others` are the keys whose reports are believed. A letter
    /// to one of them has at most `limit` bytes of objects, and one object at the least.
    pub fn among(
        vocabulary: &<R::Kind as Schema>::Vocabulary,
        writer: Writer<Keys>,
        genesis: Genesis,
        first: impl IntoIterator<Item = Envelope<R::Kind>>,
        others: impl IntoIterator<Item = PublicKey>,
        limit: usize,
    ) -> Self {
        let genesis = Envelope::Genesis(genesis);
        let run = writer.run;
        let exchange = |key| (key, Exchange::new(run.name()));
        let people = People {
            run,
            limit,
            met: 0,
            others: others.into_iter().map(exchange).collect(),
            strangers: BTreeMap::new(),
        };
        let mut objects = Objects::new(vocabulary.clone(), writer, seal_hash(&genesis));
        let first = [genesis].into_iter().chain(first);
        objects.believe(&first.map(|object| (seal_hash(&object), object)).collect());
        Self::of(objects, people)
    }

    /// This program, as a holder of another person's store.
    fn me(&self) -> Holder {
        person(&self.writer().key.key)
    }
}

/// Opens a line between two shelves that are both here, each with the secret of its person, and carries what each says
/// to the other until neither has more to say. It gives how many letters went.
///
/// # Errors
/// Those of [`Shelf::sign`].
pub fn meet<R: Recorded, S: Recorded>(
    (one, ones): (&mut Shelf<R, Signed, People>, &Secret),
    (other, others): (&mut Shelf<S, Signed, People>, &Secret),
) -> Result<usize, String> {
    one.sign(ones)?;
    other.sign(others)?;
    let open = || Line::Opened { things: Vec::new() };
    one.join(&other.me(), &open())?;
    other.join(&one.me(), &open())?;
    let mut went = 0;
    loop {
        let now = pass(one, ones, other)? + pass(other, others, one)?;
        if now == 0 {
            return Ok(went);
        }
        went += now;
    }
}

/// Carries what `from` now says to `to`, and gives how many letters that was.
fn pass<R: Recorded, S: Recorded>(
    from: &mut Shelf<R, Signed, People>,
    secret: &Secret,
    to: &mut Shelf<S, Signed, People>,
) -> Result<usize, String> {
    let letters = from.letters()?.remove(&to.me()).into_iter().flatten();
    let things = letters.filter_map(|given| match given {
        Given::Root(_) | Given::Replace { .. } => None,
        Given::Unsigned(unsigned) => Some(signed(&unsigned, secret)),
    });
    let things: Vec<Thing> = things.collect::<Result<_, _>>()?;
    let went = things.len();
    let took = things.clone();
    from.join(&to.me(), &Line::Took { things: took })?;
    to.join(&from.me(), &Line::Heard { things })?;
    Ok(went)
}
