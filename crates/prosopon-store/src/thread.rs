//! One store that several pages of a browser read, each over a thread that holds it for them.
//!
//! The thread runs the store with no view: it speaks to the device and to the server, and a page speaks to it in the
//! place of the server. It tells a page what the server has, and never what only the thread has, so a page cannot tell
//! the two apart.

use std::collections::{BTreeMap, BTreeSet};

use prodrome::event::Hash;
use prodrome::exchange::Place;
use prosopon::kept::{Line, Thing};
use prosopon::letters::{Answered, Letter};
use viewtree::Answer;
use viewtree::live::{
    Fault, Heard, Live, Msg, Reach, Slot, Source, Spoken, Syncing, Telling, Unread,
};
use viewtree::subs::Subs;

use crate::proof::{Proves, Session};
use crate::server::{Gives, SERVER, Says, Server, Stored, server};
use crate::shelf::{Recorded, Shelf};
use crate::tells::{Readings, Sent, To, names, tell};

/// A store that several pages read.
///
/// It answers a letter when it has news for its writer, and holds it until then. It keeps no list of pages: a page that is
/// closed is a letter that the host lets go. When the thread itself ends, its letters end with it: the page's line to it
/// then says that the server is not reached, and the page writes a new letter to the next thread.
pub struct Thread<R: Recorded + 'static, P: Proves + 'static = Session> {
    live: Live<Unread<Shelf<R, P, Server>>>,
    readings: Readings<R, P>,
    /// The numbers of what the thread said first when the server began to answer: at first, and after each time that it was
    /// not reached.
    begun: BTreeSet<u64>,
    held: BTreeMap<Letter, Sent>,
}

impl<R: Recorded + 'static, P: Proves + 'static> Thread<R, P> {
    /// `store`, and the values that its pages can ask for.
    #[must_use]
    pub fn new(store: Shelf<R, P, Server>, readings: Readings<R, P>) -> Self {
        Self {
            live: Live::start(store),
            readings,
            begun: BTreeSet::new(),
            held: BTreeMap::new(),
        }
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
        let answers = matches!(&spoken, Spoken::Other(name, Heard::Took(_)) if name == SERVER);
        let silent = self.begun.is_empty() || self.live.other(SERVER) != Ok(Reach::Here);
        self.live.step(Msg::Heard(spoken));
        if answers && silent && self.live.other(SERVER) == Ok(Reach::Here) {
            // A store that failed says so in each answer.
            if let Ok(store) = self.live.store() {
                let had = store.reached_by(SERVER).came().len() as u64;
                self.begun.insert(had + self.begun.len() as u64 + 1);
            }
        }
    }

    /// The store as this thread holds it, for a worker that also reads it itself.
    ///
    /// # Errors
    /// The store has no honest reading any more; the words say why.
    pub fn store(&self) -> Result<&Shelf<R, P, Server>, String> {
        self.live.store().map_err(str::to_owned)
    }

    /// A page posted `sent`, and waits for the answer to `letter`. A server that was left alone is asked again, as it is when
    /// a page asks it itself.
    pub fn asked(&mut self, letter: Letter, sent: Sent) {
        // They come in as those of another tab do. The thread says nothing of what the device has, which each page asks itself.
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

    /// The letters that can be answered now. They are held no more. A store that failed refuses each of them in its words.
    pub fn answers(&mut self) -> Vec<Answered<Stored>> {
        let held = self.held.iter();
        let answers: Vec<Answered<Stored>> = held
            .filter_map(|(letter, sent)| {
                Some(Answered {
                    letter: *letter,
                    answer: self
                        .answer(sent)
                        .unwrap_or_else(|words| Some(closed(words)))?,
                })
            })
            .collect();
        for Answered { letter, .. } in &answers {
            self.held.remove(letter);
        }
        answers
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
    fn answer(&self, sent: &Sent) -> Result<Option<Answer<Stored>>, String> {
        let store = self.live.store()?;
        let came = store.reached_by(SERVER).came();
        // A device that has a part of what the server has cannot speak for it.
        let told = store.others().told();
        if !self.begun.is_empty() || (told.said(store.objects()) && !told.lacks(store.objects())) {
            // It grows with what the server has, and each time that the server is reached again. So a page that was told that the
            // server is not reached hears that it is, also when the server has nothing new.
            let place = Place {
                run: store.writer().run.name(),
                at: (came.len() + self.begun.len()) as u64,
            };
            let refused = store.refuses(sent);
            let heard = sent.heard(&place.run);
            let news = heard != Some(place.at);
            if news || !refused.is_empty() || self.readings.asked(sent) {
                let since = heard.and_then(|at| {
                    let began = self.begun.range(..=at).count() as u64;
                    // A page can name a place that this thread never came to.
                    came.get(usize::try_from(at - began).ok()?..)
                });
                let body = store.tells(sent, refused, place, since, &self.readings)?;
                return Ok(Some(Answer::Done { body }));
            }
        }
        Ok(match self.live.other(SERVER)? {
            Reach::Failed(fault) if !self.speaks() => match fault {
                // A page that wrote nothing still sends the genesis where its device has no note that the server has it.
                Fault::Refused(words) => {
                    let mut names = sent.names();
                    let wrote = names.any(|name| name != *store.objects().genesis());
                    wrote.then(|| closed(words))
                }
                Fault::Away | Fault::Garbled => Some(Answer::Unreached),
            },
            Reach::Failed(_) | Reach::Trying(_) | Reach::Here => None,
        })
    }
}

// By hand: a derive would ask the markers `R` and `P` themselves to be `Clone`.
impl<R: Recorded + 'static, P: Proves + 'static> Clone for Thread<R, P> {
    fn clone(&self) -> Self {
        Self {
            live: self.live.clone(),
            readings: self.readings.clone(),
            begun: self.begun.clone(),
            held: self.held.clone(),
        }
    }
}

impl<R: Recorded, P: Proves> Shelf<R, P, Server> {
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
        place: Place,
        since: Option<&[Hash]>,
        readings: &Readings<R, P>,
    ) -> Result<Stored, String> {
        let part = self.objects().taken(self.reached_by(SERVER).dag());
        tell(
            self.objects(),
            &part,
            place,
            since,
            readings,
            &To::Writer(sent, refused),
        )
    }
}

/// The answer to a letter that is not taken, for the reason in `words`.
pub(crate) fn closed<B>(words: String) -> Answer<B> {
    Answer::Refused { status: 403, words }
}
