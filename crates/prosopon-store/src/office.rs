//! An office tells pages what a store has and what was refused. It judges what it is sent, where the store is its own:
//! a page hosts such an office with no server behind it. Where another program keeps the store and judges it, the office
//! only speaks for it ([`Office::over`]).
//!
//! In a store of its own, each write that arrives is judged once, over what the office has then, and the office records
//! which it refused and in what words. It holds nothing about a page: each letter says what the page that sent it holds,
//! and the office answers it from a [`Peer`] made for that one request.

use std::collections::{BTreeMap, BTreeSet};

use prodrome::dag::Dag;
use prodrome::event::{Actor, Envelope, Hash, parents_of, seal_hash};
use prodrome::exchange::Place;
use prodrome::genesis::Genesis;
use prodrome::schema::Schema;
use prodrome::sign::PublicKey;
use prodrome_json::FromJson;
use serde::Serialize;
use viewtree::replica::Needs;

use crate::objects::Objects;
use crate::proof::{Proves, Session, Signed, Writer, signed_by, speaks_for};
use crate::server::{Stored, genesis_named, named_words};
use crate::shelf::{Folded, Recorded};
use crate::tells::{Readings, Sent, To, tell};

/// A store of record: a history, readings, and who judges.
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
/// let answer = office.send(&ada, &format!(r#"{{"letter":"{empty}","needs":{{"readings":[],"holds":"everything"}}}}"#))?;
/// # assert!(answer.contains("milk"));
/// # Ok::<(), String>(())
/// ```
pub struct Office<R: Recorded, P: Proves = Session, J = Asks<R>> {
    /// The history, and the words of each object that was refused.
    objects: Objects<R::Kind, P>,
    /// It proves what the office writes.
    secret: P::Secret,
    judge: J,
    readings: Readings<R, P>,
}

// By hand: a derive would ask the markers `R` and `P` themselves to be `Clone`.
impl<R: Recorded, P: Proves, J: Clone> Clone for Office<R, P, J> {
    fn clone(&self) -> Self {
        Self {
            objects: self.objects.clone(),
            secret: self.secret.clone(),
            judge: self.judge.clone(),
            readings: self.readings.clone(),
        }
    }
}

/// A judge that asks only what a write says.
pub type Asks<R> = fn(&<R as Recorded>::Kind) -> Option<String>;

/// The judge of an office over another program's store: that program judges. It is no [`Judges`], so such an office
/// takes no send and makes no write.
#[derive(Debug, Clone, Copy)]
pub struct Elsewhere;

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
        let nothing: Asks<R> = |_| None;
        let genesis = genesis_named(store)?;
        let office = Self::over(vocabulary, writer, &genesis, &Record::default())?;
        let mut office = office.judging(nothing);
        for event in first {
            office.write(&event, 0)?;
        }
        Ok(office)
    }

    /// The store that `genesis` began, wherever it began, as `record` has it. Another program keeps it and judges it, so
    /// this office takes no send. It computes no reading.
    ///
    /// Give each office a run of its own ([`Run`](crate::run::Run)): an office numbers what it holds in the order it took
    /// it, and a record does not keep that order.
    ///
    /// As with [`Office::restore`], what nobody signed is dropped. So the host signs first what that program wrote
    /// unsigned, with [`signed_by`], and says with [`added`](crate::proof::added) for which actors that key signs:
    ///
    /// ```
    /// # use std::collections::{BTreeMap, BTreeSet};
    /// # use prodrome::change::mk_change;
    /// # use prodrome::composed::{self, Composed};
    /// # use prodrome::definitions::Definitions as D;
    /// # use prodrome::event::{Actor, Envelope, EventKind, canonical, canonical_envelope, mk_created, parse_event, seal_hash};
    /// # use prodrome::fpl::{datetime_of, parse_iso};
    /// # use prodrome::genesis::mk_genesis;
    /// # use prodrome::literal::Datetime;
    /// # use prodrome::reference::Todo;
    /// # use prodrome::schema::{both::Both, side::Side};
    /// # use prodrome::sign::Secret;
    /// # use prosopon_store::office::{Office, Record, Verdict};
    /// use prosopon_store::proof::{Keys, Signed, Writer, added, signed_by};
    /// # use prosopon_store::{run::Run, shelf::Recorded};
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
    /// # impl Recorded for Titles {
    /// #     type Kind = Composed<Todo>;
    /// #     fn print(title: &String, at: Datetime, by: &str) -> Result<String, String> {
    /// #         let made = mk_created::<Todo>(title, at, by, title, "").map_err(|e| e.to_string())?;
    /// #         Ok(canonical(&Both::<_, D>::of(Side::Left(made))))
    /// #     }
    /// #     fn event(recorded: &Self::Kind) -> Option<String> {
    /// #         match recorded.side() {
    /// #             Side::Left(made) => match &made.kind {
    /// #                 EventKind::Created { text, .. } => Some(text.clone()),
    /// #                 _ => None,
    /// #             },
    /// #             Side::Right(_) => None,
    /// #         }
    /// #     }
    /// # }
    /// # let vocabulary = composed::vocabulary::<Todo>().map_err(|e| e.to_string())?;
    /// # let at = parse_iso("2026-01-02T03:04:05").map_err(|e| e.to_string())?;
    /// # let at = datetime_of(at).map_err(|e| e.to_string())?;
    /// # let ada = Actor::new("ada").map_err(|e| e.to_string())?;
    /// # let secret = Secret::new(&"a".repeat(64)).map_err(|e| e.to_string())?;
    /// // What the other program keeps: its genesis, and a write that nobody signed.
    /// let genesis = mk_genesis("shop", &"1".repeat(32)).map_err(|e| e.to_string())?;
    /// let begun = seal_hash(&Envelope::<Composed<Todo>>::Genesis(genesis.clone()));
    /// let event = parse_event(&vocabulary, &Titles::print(&"milk".to_owned(), at, "ada")?);
    /// let write = mk_change(begun, Vec::new(), event.map_err(|e| e.to_string())?);
    /// let write = Envelope::<Composed<Todo>>::Change(write.map_err(|e| e.to_string())?);
    /// let name = seal_hash(&write);
    ///
    /// // The host's key is the root, and signs for Ada.
    /// let mut kept = added(&genesis, &[(ada.clone(), secret.public())]);
    /// kept.push(write);
    /// let record = Record {
    ///     prints: signed_by(&secret, kept).iter().map(canonical_envelope).collect(),
    ///     refused: BTreeMap::new(),
    /// };
    /// let key = Keys { key: secret.clone(), root: secret.public(), roots: BTreeSet::new() };
    /// let writer = Writer { run: Run::from([1; 32]), actor: ada, key, epoch: 0 };
    /// let office = Office::<Titles, Signed>::over(&vocabulary, writer, &genesis, &record)?;
    /// assert_eq!(office.verdict(&name), Some(Verdict::Takes));
    /// # Ok::<(), String>(())
    /// ```
    ///
    /// # Errors
    /// A name in the record is not a name.
    pub fn over(
        vocabulary: &<R::Kind as Schema>::Vocabulary,
        writer: Writer<P::Secret>,
        genesis: &Genesis,
        record: &Record,
    ) -> Result<Office<R, P, Elsewhere>, String> {
        let genesis = Envelope::Genesis(genesis.clone());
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
        let mut office = Office {
            objects,
            secret,
            judge: Elsewhere,
            readings: Readings::default(),
        };
        office.restore(record)?;
        Ok(office)
    }
}

impl<R: Recorded, P: Proves, J> Office<R, P, J> {
    /// Asks `judge` about each write that arrives and that the office did not make.
    #[must_use]
    pub fn judging<K: Judges<R, P>>(self, judge: K) -> Office<R, P, K> {
        Office {
            objects: self.objects,
            secret: self.secret,
            judge,
            readings: self.readings,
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
        self.readings = self.readings.reading::<F>(name);
        self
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

    /// Covers the tips of the history where they are many, as a write of the office's own does: a signing office writes a
    /// signed snapshot over them, and a [`Session`](crate::proof::Session) office does nothing. An office over a record
    /// that was made elsewhere has as many tips as the record, and each letter names every one. [`Office::record`] holds
    /// what this adds, so a host that keeps the record keeps it too.
    ///
    /// # Errors
    /// The history has no honest reading.
    pub fn cover(&mut self) -> Result<(), String> {
        P::covers(&mut self.objects).map_err(|e| e.to_string())?;
        self.objects.sign(&self.secret);
        Ok(())
    }

    /// `F` of the history.
    ///
    /// # Errors
    /// What is held has no honest reading.
    pub fn read<F: Folded<R, P>>(&self) -> Result<F::Value, String> {
        F::read(&self.objects.read())
    }

    /// Its first answer to a page that `needs` this.
    ///
    /// # Errors
    /// What is held has no honest reading.
    pub fn frame(&self, needs: &Needs) -> Result<Stored, String> {
        self.tell(&To::First(needs))
    }

    /// Its answer to `sent`, of what it holds by now. [`Office::send`] is [`Office::receive`] and then this. A host
    /// whose store another program judges gives that program what `sent` brings, [restores](Office::restore) what it took
    /// and what it refused, and answers with this.
    ///
    /// # Errors
    /// What is held has no honest reading.
    pub fn answer(&self, sent: &Sent) -> Result<Stored, String> {
        self.tell(&To::Writer(sent, sent.names().collect()))
    }

    /// What it says to a page: of the whole history, numbered by its size, because it only grows.
    fn tell(&self, to: &To<'_>) -> Result<Stored, String> {
        let history = self.objects.history();
        let came = self.objects.came();
        let place = Place {
            run: self.objects.writer().run.name(),
            at: came.len() as u64,
        };
        let since = to
            .heard(&place.run)
            .and_then(|at| came.get(usize::try_from(at).ok()?..));
        tell(&self.objects, history, place, since, &self.readings, to)
    }
}

impl<R: Recorded, P: Proves, J: Judges<R, P>> Office<R, P, J> {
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

    /// Takes `{letter, needs}` that `from` brings; answers in JSON.
    ///
    /// # Errors
    /// The body is not a send, or its texts have no honest reading.
    pub fn send(&mut self, from: &P::Sender, body: &str) -> Result<String, String> {
        let sent = Sent::read(body.as_bytes())?;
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
