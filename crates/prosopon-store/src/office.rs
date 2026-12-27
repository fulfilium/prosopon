//! A store of record that judges what it is sent. A page hosts it with no server behind it.
//!
//! Each write that arrives is judged once, over what the office has then, and the office records which it refused and in
//! what words. It holds nothing about a page: each letter says what the page that sent it holds, and the office answers
//! it from a [`Peer`] made for that one request.

use std::collections::{BTreeMap, BTreeSet};

use prodrome::dag::Dag;
use prodrome::event::{Actor, Envelope, Hash, parents_of, seal_hash};
use prodrome::exchange::{Peer, Place, Report};
use prodrome::schema::Schema;
use prodrome::sign::PublicKey;
use prodrome_json::FromJson;
use serde::{Deserialize, Serialize};

use crate::objects::{History, Objects};
use crate::proof::{Proves, Session, Signed, Writer, signed_by, speaks_for};
use crate::server::{Posted, Stored, Value, first_of, named_words};
use crate::shelf::{Folded, Recorded};

type Reading<R, P> =
    fn(&History<'_, <R as Recorded>::Kind, P>) -> Result<serde_json::Value, String>;

/// What a page sends: its letter, and the readings it asks for.
#[derive(Deserialize)]
pub struct Sent {
    letter: Posted,
    readings: Vec<String>,
}

impl Sent {
    /// # Errors
    /// The body is not a send.
    pub fn read(body: &str) -> Result<Self, String> {
        serde_json::from_str(body).map_err(|error| error.to_string())
    }

    /// The writes sent, each as its text.
    #[must_use]
    pub fn prints(&self) -> &[String] {
        &self.letter.0.prints
    }
}

/// Which texts an office puts in a letter. What the letter reports is the same.
#[derive(Clone, Copy)]
enum Sends {
    /// Every text the page lacks.
    History,
    /// Of those, the genesis, which a page needs to write over.
    Genesis,
}

/// A store of record: a history, a judge and readings.
///
/// ```
/// # use prodrome::composed::{self, Composed};
/// # use prodrome::definitions::Definitions as D;
/// # use prodrome::event::{EventKind, Hash, canonical, mk_created};
/// # use prodrome::literal::Datetime;
/// # use prodrome::reference::Todo;
/// # use prodrome::schema::{both::Both, side::Side};
/// # use prosopon_store::{office::Office, proof::Writer, run::Run, shelf::Recorded};
/// # use viewtree::state::{Part, Writers};
/// # struct Titles;
/// # impl Part for Titles {
/// #     type Value = Vec<String>;
/// #     type Event = String;
/// #     type Key = String;
/// #     const WRITERS: Writers = Writers::Commute;
/// #     fn apply(value: &mut Vec<String>, title: &String) { value.push(title.clone()) }
/// #     fn key(title: &String) -> String { title.clone() }
/// # }
/// impl Recorded for Titles {
///     type Kind = Composed<Todo>;
///     fn print(title: &String, at: Datetime, by: &str) -> Result<String, String> {
///         let made = mk_created::<Todo>(title, at, by, title, "").map_err(|e| e.to_string())?;
///         Ok(canonical(&Both::<_, D>::of(Side::Left(made))))
///     }
///     fn event(recorded: &Self::Kind) -> Option<String> {
///         match recorded.side() {
///             Side::Left(made) => match &made.kind {
///                 EventKind::Created { text, .. } => Some(text.clone()),
///                 _ => None,
///             },
///             Side::Right(_) => None,
///         }
///     }
/// }
/// let vocabulary = composed::vocabulary::<Todo>().map_err(|e| e.to_string())?;
/// let ada = prodrome::event::Actor::new("ada").map_err(|e| e.to_string())?;
/// let writer = Writer::session(Run::from([1; 32]), "ada", 0)?;
/// let mut office = Office::<Titles>::open(&vocabulary, writer, "shop", ["milk".to_owned()])?;
/// let run = "0".repeat(64);
/// let empty = format!("Letter(report=Begin(place=Place(run='{run}', at=1), heard=(), both=(), more=()), prints=())");
/// let answer = office.send(&ada, &format!(r#"{{"letter":"{empty}","readings":[]}}"#))?;
/// # assert!(answer.contains("milk"));
/// # Ok::<(), String>(())
/// ```
pub struct Office<R: Recorded, P: Proves = Session, J = Asks<R>> {
    /// The history, and the words of each object that was refused.
    objects: Objects<R::Kind, P>,
    /// It proves what the office writes.
    secret: P::Secret,
    judge: J,
    readings: BTreeMap<&'static str, Reading<R, P>>,
    sends: Sends,
}

// By hand: a derive would ask the markers `R` and `P` themselves to be `Clone`.
impl<R: Recorded, P: Proves, J: Clone> Clone for Office<R, P, J> {
    fn clone(&self) -> Self {
        Self {
            objects: self.objects.clone(),
            secret: self.secret.clone(),
            judge: self.judge.clone(),
            readings: self.readings.clone(),
            sends: self.sends,
        }
    }
}

/// A judge that asks only what a write says.
pub type Asks<R> = fn(&<R as Recorded>::Kind) -> Option<String>;

/// What a judge says of a write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    Takes,
    Refuses { words: String },
}

/// Who says whether a write counts.
///
/// A judge is asked once about each write, after the writes that it rests on. It is `&mut`, so one that acts on a write
/// which it takes acts once.
pub trait Judges<R: Recorded, P: Proves> {
    /// # Errors
    /// A history that it asks for has no honest reading.
    fn judge(&mut self, case: &Case<'_, R, P>) -> Result<Verdict, String>;
}

impl<R: Recorded, P: Proves, F: FnMut(&R::Kind) -> Option<String>> Judges<R, P> for F {
    fn judge(&mut self, case: &Case<'_, R, P>) -> Result<Verdict, String> {
        Ok(self(case.event).map_or(Verdict::Takes, |words| Verdict::Refuses { words }))
    }
}

/// A write that a judge is asked about.
pub struct Case<'a, R: Recorded, P: Proves> {
    pub name: Hash,
    pub event: &'a R::Kind,
    /// Who signed it, or who was signed in where it arrived.
    pub by: &'a P::By,
    /// The names of the writes that it was made over.
    deps: Vec<Hash>,
    history: &'a Dag<R::Kind>,
    /// What the office holds and what came with the write. A signature comes after what it signs, so one of a write
    /// that the office has taken may still be on its way there.
    arrived: &'a Objects<R::Kind, P>,
}

impl<R: Recorded, P: Proves> Case<'_, R, P> {
    /// `F` of what the writer saw.
    ///
    /// # Errors
    /// The history has no honest reading.
    pub fn seen<F: Folded<R, P>>(&self) -> Result<F::Value, String> {
        let names = self.history.closure(self.deps.iter().copied());
        let seen = names.into_iter();
        let seen = seen.filter_map(|name| Some((name, self.history.get(&name)?.clone())));
        F::read(&self.arrived.over(&seen.collect()))
    }

    /// `F` of what the office has now.
    ///
    /// # Errors
    /// The history has no honest reading.
    pub fn now<F: Folded<R, P>>(&self) -> Result<F::Value, String> {
        F::read(&self.arrived.over(self.history))
    }
}

/// What an office has to keep to go on after it stops.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, FromJson)]
pub struct Record {
    /// The texts of the history.
    pub prints: Vec<String>,
    /// The names of what was refused, each with the words.
    pub refused: BTreeMap<String, String>,
}

impl<R: Recorded, P: Proves> Office<R, P> {
    /// The store named `store`, with `first` as the writes that `writer` makes at once. It refuses nothing and computes
    /// no reading.
    ///
    /// A store that comes back from an old copy is another run, so a page sends it again what the copy lacks.
    ///
    /// # Errors
    /// The first objects have no honest print.
    pub fn open(
        vocabulary: &<R::Kind as Schema>::Vocabulary,
        writer: Writer<P::Secret>,
        store: &str,
        first: impl IntoIterator<Item = R::Event>,
    ) -> Result<Self, String> {
        let genesis = first_of::<R>(store)?;
        let Writer {
            run,
            actor,
            key: secret,
            epoch,
        } = writer;
        let writer = Writer {
            run,
            actor,
            key: P::key(&secret),
            epoch,
        };
        let mut objects = Objects::new(vocabulary.clone(), writer, seal_hash(&genesis));
        objects.hold(genesis);
        for event in first {
            objects.seal::<R>(&event, 0, objects.history().tips())?;
        }
        objects.sign(&secret);
        Ok(Self {
            objects,
            secret,
            judge: |_| None,
            readings: BTreeMap::new(),
            sends: Sends::History,
        })
    }
}

impl<R: Recorded, J: Judges<R, Session>> Office<R, Session, J> {
    /// Answers a send of which it takes nothing: each text it sent that is not here already is refused in `words`. The
    /// office does not record it, because it judged nothing. A page that nobody signs for says it again when it opens again,
    /// and a device would keep the no for good, so an office of signed writes has no such answer.
    ///
    /// # Errors
    /// The body is not a send, or what is held has no honest reading.
    pub fn refuse(&self, body: &str, words: &str) -> Result<String, String> {
        let sent = Sent::read(body)?;
        let mut answer = self.answer(&sent)?;
        for name in names(&sent) {
            if !self.objects.history().holds(&name) {
                let said = answer.refused.entry(name.to_hex());
                said.or_insert_with(|| words.to_owned());
            }
        }
        serde_json::to_string(&answer).map_err(|error| error.to_string())
    }
}

impl<R: Recorded, P: Proves, J: Judges<R, P>> Office<R, P, J> {
    /// Asks `judge` about each write that arrives and that the office did not make.
    #[must_use]
    pub fn judging<K: Judges<R, P>>(self, judge: K) -> Office<R, P, K> {
        Office {
            objects: self.objects,
            secret: self.secret,
            judge,
            readings: self.readings,
            sends: self.sends,
        }
    }

    /// The judge, with what it knows by now.
    #[must_use]
    pub fn judge(&self) -> &J {
        &self.judge
    }

    /// What was said of the write of this name. It is `None` for a write that is not here.
    #[must_use]
    pub fn verdict(&self, name: &Hash) -> Option<Verdict> {
        match self.objects.refused().get(name).cloned() {
            Some(words) => Some(Verdict::Refuses { words }),
            None => self.objects.history().holds(name).then_some(Verdict::Takes),
        }
    }

    /// Answers `name` with `F`.
    #[must_use]
    pub fn reading<F: Folded<R, P, Value: Serialize>>(mut self, name: &'static str) -> Self {
        self.readings.insert(name, |history| {
            serde_json::to_value(F::read(history)?).map_err(|error| error.to_string())
        });
        self
    }

    /// Sends pages values, and no texts. The values are those that a page asks for.
    #[must_use]
    pub fn values_only(mut self) -> Self {
        self.sends = Sends::Genesis;
        self
    }

    /// Writes `event` as the office's writer, made when its clock reads `at`. The judge is not asked.
    ///
    /// # Errors
    /// The event has no honest print, or what is held has no honest reading.
    pub fn write(&mut self, event: &R::Event, at: u64) -> Result<Hash, String> {
        let saw = self.objects.history().tips();
        let name = self.objects.seal::<R>(event, at, saw)?;
        self.objects.sign(&self.secret);
        Ok(name)
    }

    /// Goes on from `record`: what was judged is not judged again. What nobody signed is dropped, also where the record
    /// has it, because the office's own writes are signed before a record can hold them.
    ///
    /// # Errors
    /// A name in the record is not a name.
    pub fn restore(&mut self, record: &Record) -> Result<(), String> {
        let refused = named_words(&record.refused)?;
        self.objects
            .take(record.prints.iter().map(String::as_str), refused);
        Ok(())
    }

    /// What [`Office::restore`] goes on from.
    #[must_use]
    pub fn record(&self) -> Record {
        let history = self.objects.history();
        let prints = history.objects().keys();
        let prints = prints.filter_map(|name| String::from_utf8(history.print(name)?).ok());
        let refused = self.objects.refused().iter();
        Record {
            prints: prints.collect(),
            refused: refused
                .map(|(name, words)| (name.to_hex(), words.clone()))
                .collect(),
        }
    }

    /// Takes texts, and judges each write among them that it has not judged. What rests on a refused object is refused
    /// in the same words. A text is not taken where something that it rests on, or the proof of whose it is, is not
    /// here: the answer does not report it, so the page sends it again.
    ///
    /// An office that comes back from an old copy gets its own writes from the pages. The judge is not asked about one,
    /// nor about what it rests on: the office writes over what it took, so it took that before.
    ///
    /// # Errors
    /// The texts held and sent have no honest reading. What it took before it came to that stays taken, and what it
    /// refused stays refused.
    pub fn receive(
        &mut self,
        from: &P::Sender,
        prints: impl IntoIterator<Item = String>,
    ) -> Result<(), String> {
        // Whether a write is proven is asked of all that arrived: a signature comes after its write.
        let mut arrived = self.objects.clone();
        arrived.take(prints, BTreeMap::new());
        let held = arrived.held();
        let new = held.objects().keys().filter(|name| {
            !self.objects.history().holds(name) && !self.objects.refused().contains_key(name)
        });
        let new: BTreeSet<Hash> = new.copied().collect();
        let by = P::by(&arrived, &new, from);
        let own = new.iter().filter(|name| {
            let event = held.get(name).and_then(Envelope::event);
            event.is_some_and(|event| P::own(&arrived, name, event))
        });
        let taken_before = held.closure(own.copied());
        let in_order = held.linearise().map_err(|e| e.to_string())?;
        for name in in_order.iter().filter(|name| new.contains(name)) {
            let Some(object) = held.get(name) else {
                continue;
            };
            let parents = parents_of(object);
            let refused = |name| self.objects.refused().get(name);
            if let Some(words) = parents.iter().filter_map(refused).max() {
                let words = words.clone();
                self.objects.refuse(*name, words);
                continue;
            }
            if !parents
                .iter()
                .all(|name| self.objects.history().holds(name))
            {
                continue;
            }
            if let Some(event) = object.event()
                && !taken_before.contains(name)
            {
                let Some(by) = by.get(name) else {
                    continue;
                };
                let case = Case {
                    name: *name,
                    event,
                    by,
                    deps: parents,
                    history: self.objects.history(),
                    arrived: &arrived,
                };
                if let Verdict::Refuses { words } = self.judge.judge(&case)? {
                    self.objects.refuse(*name, words);
                    continue;
                }
            }
            self.objects.hold(object.clone());
        }
        Ok(())
    }

    /// `F` of the history.
    ///
    /// # Errors
    /// What is held has no honest reading.
    pub fn read<F: Folded<R, P>>(&self) -> Result<F::Value, String> {
        F::read(&self.objects.read())
    }

    /// Its first answer to a page. It has the history and `readings`.
    ///
    /// # Errors
    /// What is held has no honest reading.
    pub fn frame(&self, readings: &[String]) -> Result<Stored, String> {
        self.tell(Peer::new(self.run(), []), readings)
    }

    fn run(&self) -> Hash {
        self.objects.writer().run.name()
    }

    /// The answer to `sent`, once what it takes of it is taken.
    fn answer(&self, sent: &Sent) -> Result<Stored, String> {
        let mut page = Peer::new(self.run(), []);
        page.hear(sent.letter.0.report.clone());
        let mut answer = self.tell(page, &sent.readings)?;
        let refused = self.objects.refused();
        answer.refused = names(sent)
            .filter_map(|name| Some((name.to_hex(), refused.get(&name)?.clone())))
            .collect();
        Ok(answer)
    }

    /// The letter for `page` and the values of `readings`. A reading this store does not compute has no value.
    fn tell(&self, mut page: Peer, readings: &[String]) -> Result<Stored, String> {
        let history = self.objects.history();
        let mut letter = page
            .begin(history, |name| Dag::print(history, name), usize::MAX)
            .map_err(|error| error.to_string())?;
        let (Report::Begin { place, .. } | Report::Answer { place, .. }) = &mut letter.report;
        // The size of the history numbers the answers, because it only grows. Two answers with one number state the
        // same history, for two letters: the office remembers no page, so it has no other count.
        *place = Place {
            run: self.run(),
            at: history.objects().len() as u64,
        };
        match self.sends {
            Sends::History => {}
            Sends::Genesis => {
                let geneses = history.geneses();
                letter
                    .prints
                    .retain(|print| geneses.contains(&Hash::of_bytes(print.as_bytes())));
            }
        }
        let read = self.objects.read();
        let values = readings
            .iter()
            .filter_map(|name| self.readings.get_key_value(name.as_str()))
            .map(|(name, fold)| Ok(((*name).to_owned(), Value(fold(&read)?))))
            .collect::<Result<_, String>>()?;
        Ok(Stored {
            letter: Posted(letter),
            refused: BTreeMap::new(),
            values,
        })
    }

    /// Takes `{letter, readings}` that `from` brings; answers in JSON.
    ///
    /// # Errors
    /// The body is not a send, or its texts have no honest reading.
    pub fn send(&mut self, from: &P::Sender, body: &str) -> Result<String, String> {
        let sent = Sent::read(body)?;
        self.receive(from, sent.prints().iter().cloned())?;
        serde_json::to_string(&self.answer(&sent)?).map_err(|error| error.to_string())
    }
}

impl<R: Recorded, J> Office<R, Signed, J> {
    /// Says that `key` signs for `actor`. The office's own key is the root that says it, so its pages have to trust that
    /// key.
    pub fn admit(&mut self, actor: &Actor, key: &PublicKey) {
        let says = speaks_for(*self.objects.genesis(), actor, key);
        for object in signed_by(&self.secret.key, vec![says]) {
            self.objects.hold(object);
        }
    }
}

/// The names of the writes sent.
fn names(sent: &Sent) -> impl Iterator<Item = Hash> + '_ {
    sent.prints()
        .iter()
        .map(|print| Hash::of_bytes(print.as_bytes()))
}
