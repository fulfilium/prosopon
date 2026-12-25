//! A program (one model, one pure `update`, a view of the model, the sources it listens to) and the
//! runtime that steps it.

use std::collections::{BTreeSet, VecDeque};

use crate::node::{Node, On};
use crate::paint::Painter;
use crate::patch::{self, Patch};
use crate::state::ObjectKey;
use crate::still::{News, Path, Still, Window, added, count, hold, still};
use crate::subpatch::SubPatch;
use crate::subs::Subs;

pub trait Program {
    type Model;
    type Msg: Clone;
    /// What the program asks the host to do. Equal effects ask the same, so an answer to one answers the other.
    type Effect: Clone + PartialEq;
    type Flags;
    /// The name a program gives a source it listens to.
    type Slot: Ord + Clone;
    /// A listener, as data: equal sources are one listener. It holds no counter or clock, which
    /// would make every step a new source.
    type Sub: Clone + PartialEq;

    fn init(flags: Self::Flags) -> (Self::Model, Vec<Self::Effect>);
    /// `&mut` is a pure step here: nothing else holds the model.
    fn update(model: &mut Self::Model, msg: Self::Msg) -> Vec<Self::Effect>;
    fn view(model: &Self::Model) -> Node<Self::Msg>;
    /// The source `msg` is a whole reading of, if it is one. A write of the person's is pending for each source until
    /// a reading of that source ends it ([`Runtime::pend`]). A program whose sources all say changes leaves this as it
    /// is.
    fn holds(_msg: &Self::Msg) -> Option<Source<Self::Slot>> {
        None
    }
    /// The writes the model sealed itself and that the store of record has neither taken nor refused. A message that
    /// takes one out answers the person, so its picture does not wait. A program that says of a write when it reached
    /// somebody keeps it here until then. A program whose host writes for it
    /// ([`Runtime::pend`]) leaves this as it is.
    fn unanswered(_model: &Self::Model) -> BTreeSet<ObjectKey> {
        BTreeSet::new()
    }
    /// What the program listens to when the model is `model`; a program that listens to nothing
    /// leaves this as it is.
    fn subscriptions(_model: &Self::Model) -> Subs<Self::Slot, Self::Sub> {
        Subs::new()
    }
}

/// How many readings a model has taken that an older one may still lack. The first model has taken none.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Readings(u64);

/// An effect, and the readings of the oldest model of the page that asked it. A model with fewer cannot take its answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Aged<E> {
    pub effect: E,
    pub after: Readings,
}

#[derive(Debug)]
pub struct Frame<E, K, V> {
    /// Encoded; empty when the view did not move.
    pub patches: Vec<u8>,
    /// What takes the host's listeners to the model's subscriptions, which it applies before it
    /// performs an effect, so an effect may name a listener that starts in the same frame.
    pub subs: Vec<SubPatch<K, V>>,
    /// In the order `update` asked.
    pub effects: Vec<Aged<E>>,
}

/// A step before its patches are printed.
pub struct Stepped<P: Program> {
    pub patches: Vec<Patch>,
    pub subs: Vec<SubPatch<P::Slot, P::Sub>>,
    pub effects: Vec<Aged<P::Effect>>,
}

impl<P: Program> Stepped<P> {
    fn printed(self) -> Sent<P> {
        Frame {
            patches: patch::encode(&self.patches),
            subs: self.subs,
            effects: self.effects,
        }
    }
}

/// A source of readings: one of the program's slots, or the context the host tells it, which no
/// handle names.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Source<S> {
    Context,
    Slot(S),
}

/// Which model the lists of the page are a view of. The rest of the page is always of the model now.
enum Picture<M> {
    /// The model now.
    Now,
    /// An older one, which has taken `readings`: the view of the model now would change `rows` rows and move one that is
    /// in view. The page lacks `new` of them.
    Behind {
        model: M,
        readings: Readings,
        rows: u32,
        new: u32,
    },
}

pub struct Runtime<P: Program> {
    /// Every message so far, folded.
    model: P::Model,
    readings: Readings,
    picture: Picture<P::Model>,
    painter: Painter<P::Msg>,
    /// What the host listens to: the subscriptions of the model as of the last frame.
    active: Subs<P::Slot, P::Sub>,
    /// The view the painter last drew.
    shown: Node<P::Msg>,
    /// The rows in view, as the host last reported them.
    window: Window,
    /// The rows of the page that a message of nobody's asking drew, and that have not been in view since.
    unseen: BTreeSet<Path>,
    /// The person's writes the tab has named, oldest first, at most [`KEPT`].
    writes: VecDeque<Write<P::Slot>>,
}

/// How many writes a page keeps: as many as the tab keeps the names of (`web/src/prosopon/writes.ts`).
const KEPT: usize = 64;

/// A write of the person's, as a page knows it.
struct Write<S> {
    name: ObjectKey,
    /// The sources that heard the box's last word on it. Each ends it for itself, since one can answer it before
    /// another does.
    ended: BTreeSet<Option<Source<S>>>,
}

/// What the state a message was read at holds of the person's writes, as the host found out from the
/// store. A host that cannot tell says nothing, which is the safe side: the message is then a reading.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Covered {
    /// The writes the state includes.
    pub includes: BTreeSet<ObjectKey>,
    /// The writes the box has had its last word on in that state, which are no longer pending for the message's
    /// source. A message whose state includes or ends a pending write is the person's: a refused write is in no state.
    pub ends: BTreeSet<ObjectKey>,
}

/// What the host knows of a message from outside before the runtime reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hearing {
    /// None of the others: a reading.
    Reading,
    /// The answer to an ask the person's own step made, as old as [`Aged::after`]: no row it draws is news.
    Asked(Readings),
    /// A state that only the person's own steps changed: a row of somebody else's that waited is news still.
    Own,
    /// The first message of a source: the page's load.
    Load,
}

/// Whose a change is: who made what a reading shows, and whose the frame of a message from outside is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(
    feature = "host",
    derive(prodrome_json::FromJson, serde::Serialize, ts_rs::TS)
)]
pub enum Whose {
    /// The person's, on this page or another device of theirs: the answer to an ask of their step or to a write of
    /// theirs, a move of the address, a reading of what they alone changed, or a message read at a state that includes or
    /// ends a pending write. The asks of the frame are the person's too, but for a timer's.
    Person,
    /// Not the person's: a reading, an answer to an ask that was not theirs, or a load.
    Outside,
}

type Sent<P> = Frame<<P as Program>::Effect, <P as Program>::Slot, <P as Program>::Sub>;

impl<P: Program> Runtime<P> {
    /// The first frame starts every source of the first model.
    pub fn start(flags: P::Flags) -> (Self, Sent<P>) {
        let (model, effects) = P::init(flags);
        let shown = P::view(&model);
        let (painter, patches) = Painter::start(shown.clone());
        let next = P::subscriptions(&model);
        let subs = Subs::new().diff(&next);
        let frame = Frame {
            patches: patch::encode(&patches),
            subs,
            effects: aged(effects, Readings::default(), &[], Readings::default()),
        };
        (
            Self {
                model,
                readings: Readings::default(),
                picture: Picture::Now,
                painter,
                active: next,
                shown,
                window: Window::default(),
                unseen: BTreeSet::new(),
                writes: VecDeque::new(),
            },
            frame,
        )
    }

    pub fn model(&self) -> &P::Model {
        &self.model
    }

    /// The model the lists of the page are a view of.
    pub fn seen(&self) -> &P::Model {
        match &self.picture {
            Picture::Now => &self.model,
            Picture::Behind { model, .. } => model,
        }
    }

    /// The readings that the model of the page's lists has taken.
    fn seen_readings(&self) -> Readings {
        match self.picture {
            Picture::Now => self.readings,
            Picture::Behind { readings, .. } => readings,
        }
    }

    /// How many rows the view of the model now would change; none when that is the view on the page.
    #[must_use]
    pub fn waiting(&self) -> u32 {
        match self.picture {
            Picture::Now => 0,
            Picture::Behind { rows, .. } => rows,
        }
    }

    /// What the reader is told of what they cannot see.
    #[must_use]
    pub fn news(&self) -> News {
        let unseen = count(self.unseen.len());
        match self.picture {
            Picture::Behind { rows, new: 0, .. } if unseen == 0 => News::Changed { rows },
            Picture::Now if unseen == 0 => News::None,
            Picture::Now => News::New { rows: unseen },
            Picture::Behind { new, .. } => News::New {
                rows: unseen.saturating_add(new),
            },
        }
    }

    /// The element of the first new row the page draws out of view, for the host to take the reader to. It is told from
    /// then on, so a row that can never come into view does not hold the ones after it back.
    pub fn next_new(&mut self) -> Option<u32> {
        let mut rows = self.painter.rows().into_iter();
        let (id, path) = rows.find(|(_, path)| self.unseen.contains(path))?;
        self.unseen.remove(&path);
        Some(id)
    }

    /// The rows in view, as last reported.
    pub fn window(&self) -> &Window {
        &self.window
    }

    pub fn active(&self) -> &Subs<P::Slot, P::Sub> {
        &self.active
    }

    /// Steps the model and draws it, whatever that moves.
    pub fn send(&mut self, msg: P::Msg) -> Sent<P> {
        self.advance(msg).printed()
    }

    /// The patches and effects of a step, for a reader that does not look at the subscriptions.
    pub fn step(&mut self, msg: P::Msg) -> (Vec<Patch>, Vec<P::Effect>) {
        let Stepped {
            patches, effects, ..
        } = self.advance(msg);
        let effects = effects.into_iter().map(|aged| aged.effect);
        (patches, effects.collect())
    }

    pub fn advance(&mut self, msg: P::Msg) -> Stepped<P> {
        let effects = P::update(&mut self.model, msg);
        let patches = self.now();
        self.stepped(patches, effects, &[])
    }

    /// Draws the model now.
    fn now(&mut self) -> Vec<Patch> {
        self.picture = Picture::Now;
        self.paint(P::view(&self.model))
    }

    fn paint(&mut self, view: Node<P::Msg>) -> Vec<Patch> {
        self.shown = view;
        let patches = self.painter.paint(self.shown.clone());
        if !self.unseen.is_empty() {
            let drawn: BTreeSet<Path> = self.painter.rows().into_iter().map(|row| row.1).collect();
            self.unseen.retain(|path| drawn.contains(path));
        }
        patches
    }

    /// The rows that the page draws and `before`, the view it was of, lacks are new to the reader.
    fn tell(&mut self, before: &Node<P::Msg>) {
        self.unseen.extend(added(before, &self.shown));
    }

    /// Draws the model now, and the reader is told of what that adds.
    fn let_in(&mut self) -> Vec<Patch> {
        match self.picture {
            Picture::Now => Vec::new(),
            Picture::Behind { .. } => {
                let before = self.shown.clone();
                let patches = self.now();
                self.tell(&before);
                patches
            }
        }
    }

    /// The step that drew `patches` and asked `effects`, with what takes the listeners to the model's. The older model
    /// of the page asked `older` in the same step.
    fn stepped(
        &mut self,
        patches: Vec<Patch>,
        effects: Vec<P::Effect>,
        older: &[P::Effect],
    ) -> Stepped<P> {
        let next = P::subscriptions(&self.model);
        let subs = self.active.diff(&next);
        self.active = next;
        Stepped {
            patches,
            subs,
            effects: aged(effects, self.readings, older, self.seen_readings()),
        }
    }

    /// The view drawn from nothing, which a painted DOM must equal when no control is busy: the
    /// busy mark belongs to the host, not to the view.
    #[must_use]
    pub fn fresh(&self) -> Vec<u8> {
        patch::encode(&Painter::start(self.page()).1)
    }

    /// What the page shows, a function of the two models.
    fn page(&self) -> Node<P::Msg> {
        let now = P::view(&self.model);
        match &self.picture {
            Picture::Now => now,
            Picture::Behind { model, .. } => hold(&P::view(model), &now),
        }
    }

    #[must_use]
    pub fn is_busy(&self, id: u32) -> bool {
        self.painter.is_busy(id)
    }

    /// Draws the element `id` busy until [`Runtime::clear_busy`]. `None` when it is no longer drawn.
    pub fn mark_busy(&mut self, id: u32) -> Option<Patch> {
        self.painter.mark_busy(id)
    }

    /// Draws the element `id` as the view says; `None` if it was not busy or is gone.
    pub fn clear_busy(&mut self, id: u32) -> Option<Patch> {
        self.painter.clear_busy(id)
    }

    /// `None` when no handler answers, so the painter leaves the event to the browser.
    pub fn event(&mut self, id: u32, on: On, words: String) -> Option<Sent<P>>
    where
        P::Model: Clone,
    {
        let msg = self.painter.message(id, on, words)?;
        Some(self.own(msg))
    }
}

/// `effects`, asked by a model that has taken `readings`; the page's older model, which has taken `seen`, asked `older`.
fn aged<E: PartialEq>(
    effects: Vec<E>,
    readings: Readings,
    older: &[E],
    seen: Readings,
) -> Vec<Aged<E>> {
    let age = |effect| Aged {
        after: if older.contains(&effect) {
            seen
        } else {
            readings
        },
        effect,
    };
    effects.into_iter().map(age).collect()
}

impl<P: Program<Model: Clone>> Runtime<P> {
    /// The model takes `msg`; its effects, and the model the lists of the page are a view of.
    fn heard(&mut self, msg: P::Msg) -> (Vec<P::Effect>, P::Model) {
        let seen = self.seen().clone();
        (P::update(&mut self.model, msg), seen)
    }

    /// The model has taken a reading that `seen`, the model of the page's lists until now, has not.
    fn read(&mut self, seen: P::Model) -> Vec<Patch> {
        let readings = self.seen_readings();
        self.readings.0 += 1;
        self.weigh(seen, readings)
    }

    /// Draws the model now if that leaves the rows in view as the view of `seen`, which has taken `readings`, has them;
    /// else the lists stay those of `seen`. The rest of the page is of the model now either way, so it is there when the rows are weighed.
    fn weigh(&mut self, seen: P::Model, readings: Readings) -> Vec<Patch> {
        let now = P::view(&self.model);
        let shown = match self.picture {
            // The view of `seen` is on the page already.
            Picture::Now => hold(&self.shown, &now),
            Picture::Behind { .. } => hold(&P::view(&seen), &now),
        };
        match still(&shown, &now, &self.window) {
            Still::Taken => {
                self.picture = Picture::Now;
                let patches = self.paint(now);
                self.tell(&shown);
                patches
            }
            Still::Waiting { rows } => {
                let new = count(added(&shown, &now).len());
                self.picture = Picture::Behind {
                    model: seen,
                    readings,
                    rows,
                    new,
                };
                self.paint(shown)
            }
        }
    }

    /// A message the person did not make. The model takes it and its effects go; the page shows it when that leaves the
    /// rows in view as they were.
    pub fn reading(&mut self, msg: P::Msg) -> Sent<P> {
        let (effects, seen) = self.heard(msg);
        let patches = self.read(seen);
        self.stepped(patches, effects, &[]).printed()
    }

    /// A message from outside, as the host heard it. An answer to what the person asked, or to a write the model sealed,
    /// a move of the address, what the person alone changed, and a source's first message are shown at once and let in
    /// nothing else, as a step of the person's own does. But the page's older model cannot take the answer to an ask made
    /// from a reading that it lacks, so that answer shows all that waited. Any other is a reading. A state that includes or ends a write of
    /// theirs pending for its source then shows all that waited, as [`apply`](Self::apply) does.
    pub fn hear(&mut self, msg: P::Msg, hearing: Hearing, covered: &Covered) -> (Sent<P>, Whose) {
        let source = P::holds(&msg);
        let speaks = self
            .pending(source.as_ref())
            .any(|name| covered.includes.contains(name) || covered.ends.contains(name));
        for write in &mut self.writes {
            if covered.ends.contains(&write.name) {
                write.ended.insert(source.clone());
            }
        }
        // An answer to what the person asked is theirs whatever the model says of it.
        let unanswered = |model: &P::Model| match hearing {
            Hearing::Asked(_) | Hearing::Own => BTreeSet::new(),
            Hearing::Reading | Hearing::Load => P::unanswered(model),
        };
        let before = unanswered(&self.model);
        let seen_readings = self.seen_readings();
        let waited = match hearing {
            Hearing::Asked(after) if seen_readings < after => {
                added(&self.shown, &P::view(&self.model))
            }
            Hearing::Own => added(&self.shown, &P::view(&self.model)),
            Hearing::Asked(_) | Hearing::Reading | Hearing::Load => BTreeSet::new(),
        };
        let (effects, seen) = self.heard(msg.clone());
        let answers = !before.is_subset(&unanswered(&self.model));
        // The paint drops those that the message does not draw.
        self.unseen.extend(waited);
        let ((patches, older), whose) = match hearing {
            // It may bring rows of somebody else's with its answer.
            Hearing::Reading if answers => {
                let before = self.shown.clone();
                let drawn = self.both(msg);
                self.tell(&before);
                (drawn, Whose::Person)
            }
            Hearing::Load if answers => (self.both(msg), Whose::Person),
            Hearing::Asked(after) if seen_readings < after => {
                ((self.now(), Vec::new()), Whose::Person)
            }
            Hearing::Asked(_) | Hearing::Own => (self.both(msg), Whose::Person),
            Hearing::Load => (self.both(msg), Whose::Outside),
            Hearing::Reading => ((self.read(seen), Vec::new()), Whose::Outside),
        };
        let (patches, whose) = if speaks {
            ([patches, self.let_in()].concat(), Whose::Person)
        } else {
            (patches, whose)
        };
        (self.stepped(patches, effects, &older).printed(), whose)
    }

    /// The person wrote `name`, on this page or another, and `read` is what the last state heard from each source
    /// holds of it: the write is pending for a source until a state of that source ends it. A state already heard that
    /// includes or ends it is the person's, so the page shows the model now.
    pub fn pend(
        &mut self,
        name: ObjectKey,
        read: impl IntoIterator<Item = (Option<Source<P::Slot>>, Covered)>,
    ) -> Vec<u8> {
        let known = self.writes.iter().position(|write| write.name == name);
        if let Some(write) = known.and_then(|at| self.writes.remove(at)) {
            self.writes.push_back(write);
            return Vec::new();
        }
        let mut write = Write {
            name,
            ended: BTreeSet::new(),
        };
        let mut whose = Whose::Outside;
        for (source, covered) in read {
            let ends = covered.ends.contains(&write.name);
            if ends || covered.includes.contains(&write.name) {
                whose = Whose::Person;
            }
            if ends {
                write.ended.insert(source);
            }
        }
        self.writes.push_back(write);
        if self.writes.len() > KEPT {
            self.writes.pop_front();
        }
        match whose {
            Whose::Person => self.apply(),
            Whose::Outside => Vec::new(),
        }
    }

    /// Every write the page keeps.
    #[must_use]
    pub fn writes(&self) -> BTreeSet<ObjectKey> {
        self.writes.iter().map(|write| write.name.clone()).collect()
    }

    /// The writes `source` has not yet heard the box's last word on.
    pub fn pending(&self, source: Option<&Source<P::Slot>>) -> impl Iterator<Item = &ObjectKey> {
        let source = source.cloned();
        self.writes
            .iter()
            .filter(move |write| !write.ended.contains(&source))
            .map(|write| &write.name)
    }

    /// A step of the person's own. A handler belongs to the page, so while the page is behind, `msg` was said of the
    /// older model: that one takes it too and the page shows it at once, while the effects are those of the model now.
    pub fn own(&mut self, msg: P::Msg) -> Sent<P> {
        let effects = P::update(&mut self.model, msg.clone());
        let (patches, older) = self.both(msg);
        self.stepped(patches, effects, &older).printed()
    }

    /// Shows what `msg`, which the model has taken, does to the page the person looks at. Beside the patches, what the
    /// older model of the page asked: the effects that go are the model's.
    fn both(&mut self, msg: P::Msg) -> (Vec<Patch>, Vec<P::Effect>) {
        match &self.picture {
            Picture::Now => (self.now(), Vec::new()),
            Picture::Behind {
                model, readings, ..
            } => {
                let (mut seen, readings) = (model.clone(), *readings);
                let older = P::update(&mut seen, msg);
                (self.weigh(seen, readings), older)
            }
        }
    }

    /// Shows the model now, whatever that moves; the patches.
    pub fn apply(&mut self) -> Vec<u8> {
        patch::encode(&self.let_in())
    }

    /// The rows in view are those the painted elements `ids` name, and the browser keeps `anchor` in its place
    /// ([`Painter::window`]); the patches of what this lets the page show.
    pub fn look(&mut self, anchor: Option<u32>, ids: &[u32]) -> Vec<u8> {
        self.window = self.painter.window(anchor, ids);
        for path in self.window.paths() {
            self.unseen.remove(path);
        }
        match &self.picture {
            Picture::Now => Vec::new(),
            Picture::Behind {
                model, readings, ..
            } => {
                let patches = self.weigh(model.clone(), *readings);
                patch::encode(&patches)
            }
        }
    }
}
