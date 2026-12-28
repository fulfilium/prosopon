//! One store that several pages of a browser read, each over a thread that holds it for them.
//!
//! The thread runs the store with no view: it speaks to the device and to the server, and a page speaks to it in the
//! place of the server. It tells a page what the server has, and never what only the thread has, so a page cannot tell
//! the two apart.

use std::collections::{BTreeMap, BTreeSet};

use prodrome::event::Hash;
use prodrome::exchange::{Place, Report};
use prodrome::schema::Schema;
use prosopon::kept::{Device, Line, Thing};
use viewtree::live::{
    Fault, Heard, Live, Msg, Reach, Slot, Source, Spoken, Syncing, Telling, Unread,
};
use viewtree::subs::Subs;

use crate::proof::{Proves, Session, Writer};
use crate::server::{Gives, SERVER, Says, Server, Stored, server};
use crate::shelf::{Recorded, Shelf};
use crate::tells::{Readings, Sent, To, tell};

/// The letter of one page that waits for its answer, as the host names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Letter(pub u32);

/// What a page hears back on a letter.
#[derive(Debug)]
pub struct Reply {
    pub letter: Letter,
    pub heard: Heard<Stored, String>,
}

/// A store that several pages read.
///
/// It answers a letter when it has news for its writer, and holds it until then. It keeps no list of pages: a page that is
/// closed is a letter that the host lets go. When the thread itself ends, its letters end with it: the page's line to it
/// then says that the server is not reached, and the page writes a new letter to the next thread.
pub struct Thread<R: Recorded + 'static, P: Proves + 'static = Session> {
    live: Live<Unread<Shelf<R, P, Server>>>,
    readings: Readings<R, P>,
    held: BTreeMap<Letter, Sent>,
}

impl<R: Recorded + 'static, P: Proves + 'static> Thread<R, P> {
    /// The store that `opening` begins, as [`Shelf::open`] opens it, and the values that its pages can ask for.
    ///
    /// # Errors
    /// Those of [`Shelf::open`].
    pub fn open(
        vocabulary: &<R::Kind as Schema>::Vocabulary,
        writer: Writer<P::Key>,
        opening: &Stored,
        device: &Device,
        readings: Readings<R, P>,
    ) -> Result<Self, String> {
        let shelf = Shelf::open(vocabulary, writer, opening, device)?;
        Ok(Self {
            live: Live::start(shelf),
            readings,
            held: BTreeMap::new(),
        })
    }

    /// The lines to the device and to the server. The person acts on a page, so an end of a wait and an Undo are not here.
    #[must_use]
    pub fn lines(&self) -> Subs<Slot, Telling<Gives>> {
        let sources = self.live.sources();
        let lines = sources.iter().filter_map(|(slot, source)| match source {
            Source::Store(telling) => Some((slot.clone(), telling.clone())),
            Source::Undo(_) | Source::Waits(_) => None,
        });
        lines.collect()
    }

    pub fn heard(&mut self, spoken: Spoken<Says>) {
        self.live.step(Msg::Heard(spoken));
    }

    /// A page posted `sent`, and waits for the answer to `letter`. A server that was left alone is asked again, as it is when
    /// a page asks it itself.
    pub fn asked(&mut self, letter: Letter, sent: Sent) {
        // The writes of a page are the person's, as those that another tab gave the device are.
        let things = sent.prints().iter().cloned().map(Thing::from).collect();
        self.heard(Spoken::Device(Heard::Took(Says::Device(Line::Heard {
            things,
        }))));
        if !self.speaks() {
            self.heard(Spoken::Other(SERVER.to_owned(), Heard::Online));
        }
        self.held.insert(letter, sent);
    }

    /// Nobody waits for the answer to `letter` any more.
    pub fn let_go(&mut self, letter: Letter) {
        self.held.remove(&letter);
    }

    /// The letters that can be answered now. They are held no more.
    ///
    /// # Errors
    /// What is held has no honest reading, or the store failed before.
    pub fn answers(&mut self) -> Result<Vec<Reply>, String> {
        let mut answers = Vec::new();
        for (letter, sent) in &self.held {
            if let Some(heard) = self.answer(sent)? {
                answers.push(Reply {
                    letter: *letter,
                    heard,
                });
            }
        }
        for Reply { letter, .. } in &answers {
            self.held.remove(letter);
        }
        Ok(answers)
    }

    /// Whether the server is asked now.
    fn speaks(&self) -> bool {
        let lines = self.lines();
        let line = lines
            .iter()
            .find(|(slot, _)| **slot == Slot::Store(server()));
        line.is_some_and(|(_, telling)| matches!(telling.syncing, Syncing::Send { .. }))
    }

    /// The answer to `sent`, or none while there is nothing to say to it.
    fn answer(&self, sent: &Sent) -> Result<Option<Heard<Stored, String>>, String> {
        let store = self.live.store()?;
        let refused = store.refuses(sent);
        let place = store.told();
        let heard = heard(&sent.letter.0.report, &place.run);
        if heard != place.at || !refused.is_empty() || self.readings.asked(sent) {
            return store
                .tells(sent, refused, &self.readings)
                .map(Heard::Took)
                .map(Some);
        }
        if self.speaks() {
            return Ok(None);
        }
        Ok(match self.live.other(SERVER)? {
            Reach::Failed(Fault::Refused(words)) | Reach::Trying(Fault::Refused(words)) => {
                (!sent.prints().is_empty()).then_some(Heard::Refused(words))
            }
            Reach::Failed(Fault::Away | Fault::Garbled)
            | Reach::Trying(Fault::Away | Fault::Garbled) => Some(Heard::Unreached),
            Reach::Here => None,
        })
    }
}

impl<R: Recorded, P: Proves> Shelf<R, P, Server> {
    /// Numbers what this shelf says of the server: it only learns that the server has more.
    fn told(&self) -> Place {
        Place {
            run: self.writer().run.name(),
            at: self.reached_by(SERVER).objects().len() as u64,
        }
    }

    /// What the server refused of what the writer of `sent` has.
    fn refuses(&self, sent: &Sent) -> BTreeSet<Hash> {
        let refused = self.objects().refused();
        if refused.is_empty() {
            return BTreeSet::new();
        }
        let has = names(&sent.letter.0.report).copied().chain(sent.names());
        let has = self.objects().held().closure(has);
        has.into_iter()
            .filter(|name| refused.contains_key(name))
            .collect()
    }

    /// The answer to `sent`, of what the server has.
    fn tells(
        &self,
        sent: &Sent,
        refused: BTreeSet<Hash>,
        readings: &Readings<R, P>,
    ) -> Result<Stored, String> {
        let part = self.objects().taken(self.reached_by(SERVER));
        tell(
            self.objects(),
            &part,
            self.told(),
            readings,
            &To::Writer(sent, refused),
        )
    }
}

/// The number of the newest letter of `run` that the writer of `report` had heard. It is 0 where there was none.
fn heard(report: &Report, run: &Hash) -> u64 {
    let heard = match report {
        Report::Begin { heard, .. } => heard.get(run).copied(),
        Report::Answer { heard, .. } => (heard.run == *run).then_some(heard.at),
    };
    heard.unwrap_or(0)
}

/// Every name that `report` states.
fn names(report: &Report) -> impl Iterator<Item = &Hash> {
    let (Report::Begin { both, more, .. } | Report::Answer { both, more, .. }) = report;
    both.iter().chain(more)
}
