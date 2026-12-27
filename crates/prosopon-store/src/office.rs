//! A store of record that a page hosts, with no server behind it.
//!
//! It is a set of texts, and taking is union. Which writes are refused is not stored: it is the judgment of each
//! event in the set, so the answer does not depend on the order or the batches the texts came in. It holds nothing
//! about a page: each letter says what the page that sent it holds, and the office answers it from a [`Peer`] made for
//! that one request.

use std::collections::BTreeMap;

use prodrome::dag::Dag;
use prodrome::event::Hash;
use prodrome::exchange::{Peer, Place, Report};
use prodrome::schema::Schema;
use prodrome_wasm_exports::Replica;
use serde::{Deserialize, Serialize};
use viewtree::replica::Store as _;

use crate::covers::refusals;
use crate::run::Run;
use crate::shelf::{Folded, Posted, Recorded, Shelf, Stored, Value, genesis};

type Reading<R> = fn(&Replica<<R as Recorded>::Kind>) -> Result<serde_json::Value, String>;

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

/// A store of record a page hosts: a set of texts, a refusal and readings.
///
/// ```
/// # use prodrome::composed::{self, Composed};
/// # use prodrome::definitions::Definitions as D;
/// # use prodrome::event::{EventKind, Hash, canonical, mk_created};
/// # use prodrome::literal::Datetime;
/// # use prodrome::reference::Todo;
/// # use prodrome::schema::{both::Both, side::Side};
/// # use prosopon_store::{office::Office, run::Run, shelf::Recorded};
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
/// let mut office = Office::<Titles>::open(&vocabulary, Run::from([1; 32]), "shop", "ada", 0, ["milk".to_owned()])?;
/// let run = "0".repeat(64);
/// let empty = format!("Letter(report=Begin(place=Place(run='{run}', at=1), heard=(), both=(), more=()), prints=())");
/// let answer = office.send(&format!(r#"{{"letter":"{empty}","readings":[]}}"#))?;
/// # assert!(answer.contains("milk"));
/// # Ok::<(), String>(())
/// ```
pub struct Office<R: Recorded> {
    run: Run,
    /// The texts taken, none of them marked refused.
    taken: Shelf<R>,
    judge: fn(&R::Kind) -> Option<String>,
    readings: BTreeMap<&'static str, Reading<R>>,
    sends: Sends,
}

impl<R: Recorded> Office<R> {
    /// The store named `store`, with `first` as `actor`'s writes at `epoch` ms, as this `run` of the program has it.
    /// It refuses nothing and computes no reading.
    ///
    /// A store that comes back from an old copy is another run, so a page sends it again what the copy lacks.
    ///
    /// # Errors
    /// The first objects have no honest print.
    pub fn open(
        vocabulary: &<R::Kind as Schema>::Vocabulary,
        run: Run,
        store: &str,
        actor: &str,
        epoch: u64,
        first: impl IntoIterator<Item = R::Event>,
    ) -> Result<Self, String> {
        let mut taken = Shelf::new(vocabulary, run, actor, epoch, &genesis::<R>(store)?)?;
        for event in first {
            taken.seal(&event, 0)?;
        }
        Ok(Self {
            run,
            taken,
            judge: |_| None,
            readings: BTreeMap::new(),
            sends: Sends::History,
        })
    }

    /// Refuses each event `judge` words.
    #[must_use]
    pub fn judging(mut self, judge: fn(&R::Kind) -> Option<String>) -> Self {
        self.judge = judge;
        self
    }

    /// Answers `name` with `F`.
    #[must_use]
    pub fn reading<F: Folded<R, Value: Serialize>>(mut self, name: &'static str) -> Self {
        self.readings.insert(name, |replica| {
            serde_json::to_value(F::read(replica)?).map_err(|error| error.to_string())
        });
        self
    }

    /// Sends pages values, and no texts. The values are those that a page asks for.
    #[must_use]
    pub fn values_only(mut self) -> Self {
        self.sends = Sends::Genesis;
        self
    }

    /// Takes texts.
    ///
    /// # Errors
    /// The texts held and sent have no honest reading.
    pub fn receive(&mut self, prints: impl IntoIterator<Item = String>) -> Result<(), String> {
        self.taken.take(prints)
    }

    /// Answers a send of which it takes nothing: each text it sent that is not here already is refused in `words`.
    ///
    /// # Errors
    /// The body is not a send, or what is held has no honest reading.
    pub fn refuse(&self, body: &str, words: &str) -> Result<String, String> {
        let sent = Sent::read(body)?;
        let mut answer = self.answer(&sent)?;
        for name in names(&sent) {
            if !self.taken.holds(&name) {
                answer.refused.insert(name.to_hex(), words.to_owned());
            }
        }
        serde_json::to_string(&answer).map_err(|error| error.to_string())
    }

    /// The history: the texts taken, without the refused ones and what rests on them.
    fn judged(&self) -> Result<Replica<R::Kind>, String> {
        let refused = self
            .taken
            .all()
            .read()?
            .nodes
            .iter()
            .filter_map(|node| Some((*node.name(), (self.judge)(node.event()?)?)))
            .collect();
        self.taken.without(&refused)
    }

    /// `F` of the history.
    ///
    /// # Errors
    /// What is held has no honest reading.
    pub fn read<F: Folded<R>>(&self) -> Result<F::Value, String> {
        F::read(&self.judged()?)
    }

    /// Its first answer to a page. It has the history and `readings`.
    ///
    /// # Errors
    /// What is held has no honest reading.
    pub fn frame(&self, readings: &[String]) -> Result<Stored, String> {
        self.tell(Peer::new(self.run.name(), []), &self.judged()?, readings)
    }

    /// How many texts were taken numbers the answers. Two answers with one number state the same history, for two
    /// letters: the office remembers no page, so it has no other count.
    fn place(&self) -> Result<Place, String> {
        let at = self.taken.all().read()?.dag.objects().len() as u64;
        Ok(Place {
            run: self.run.name(),
            at,
        })
    }

    /// The answer to `sent`, once what it takes of it is taken.
    fn answer(&self, sent: &Sent) -> Result<Stored, String> {
        let mut page = Peer::new(self.run.name(), []);
        page.hear(sent.letter.0.report.clone());
        let judged = self.judged()?;
        let mut answer = self.tell(page, &judged, &sent.readings)?;
        let refused = refusals(&judged)?;
        answer.refused = names(sent)
            .filter_map(|name| Some((name.to_hex(), refused.get(&name)?.clone())))
            .collect();
        Ok(answer)
    }

    /// The letter for `page` and the values of `readings`. A reading this store does not compute has no value.
    fn tell(
        &self,
        mut page: Peer,
        judged: &Replica<R::Kind>,
        readings: &[String],
    ) -> Result<Stored, String> {
        let history = judged.read()?.dag;
        let mut letter = page
            .begin(history, |name| Dag::print(history, name), usize::MAX)
            .map_err(|error| error.to_string())?;
        let (Report::Begin { place, .. } | Report::Answer { place, .. }) = &mut letter.report;
        *place = self.place()?;
        match self.sends {
            Sends::History => {}
            Sends::Genesis => {
                let geneses = history.geneses();
                letter
                    .prints
                    .retain(|print| geneses.contains(&Hash::of_bytes(print.as_bytes())));
            }
        }
        let values = readings
            .iter()
            .filter_map(|name| self.readings.get_key_value(name.as_str()))
            .map(|(name, read)| Ok(((*name).to_owned(), Value(read(judged)?))))
            .collect::<Result<_, String>>()?;
        Ok(Stored {
            letter: Posted(letter),
            refused: BTreeMap::new(),
            values,
        })
    }

    /// Takes `{letter, readings}`; answers in JSON.
    ///
    /// # Errors
    /// The body is not a send, or its texts have no honest reading.
    pub fn send(&mut self, body: &str) -> Result<String, String> {
        let sent = Sent::read(body)?;
        self.receive(sent.prints().iter().cloned())?;
        serde_json::to_string(&self.answer(&sent)?).map_err(|error| error.to_string())
    }
}

/// The names of the writes sent.
fn names(sent: &Sent) -> impl Iterator<Item = Hash> + '_ {
    sent.prints()
        .iter()
        .map(|print| Hash::of_bytes(print.as_bytes()))
}
