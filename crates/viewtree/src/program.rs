//! A program (one model, one pure `update`, a view of the model, the sources it listens to) and the
//! runtime that steps it.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::node::{Node, On};
use crate::paint::Painter;
use crate::patch::{self, Patch};
use crate::state::ObjectKey;
use crate::still::{Still, Window, still};
use crate::subpatch::SubPatch;
use crate::subs::Subs;

pub trait Program {
    type Model;
    type Msg: Clone;
    type Effect;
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
    /// The source `msg` is a whole reading of, if it is one: `update` then replaces what that source
    /// said before, so a reading that waits is replaced by a newer one of its source. Any other
    /// message is a change, which `update` steps and no later message stands for; every held change
    /// goes through, in order. A reading's `update` replaces its source's state and reads no other
    /// source's state, and a change is a barrier: a reading it came after is not replaced. A program whose sources all say changes leaves this as it is.
    fn holds(_msg: &Self::Msg) -> Option<Source<Self::Slot>> {
        None
    }
    /// The writes the model sealed itself and that the store of record has neither taken nor refused. A message that
    /// takes one out answers the person, so it is not a reading that waits. A program whose host writes for it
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

#[derive(Debug)]
pub struct Frame<E, K, V> {
    /// Encoded; empty when the view did not move.
    pub patches: Vec<u8>,
    /// What takes the host's listeners to the model's subscriptions, which it applies before it
    /// performs an effect, so an effect may name a listener that starts in the same frame.
    pub subs: Vec<SubPatch<K, V>>,
    /// In the order `update` asked.
    pub effects: Vec<E>,
}

/// A step before its patches are printed.
pub struct Stepped<P: Program> {
    pub patches: Vec<Patch>,
    pub subs: Vec<SubPatch<P::Slot, P::Sub>>,
    pub effects: Vec<P::Effect>,
}

/// A source of readings: one of the program's slots, or the context the host tells it, which no
/// handle names.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Source<S> {
    Context,
    Slot(S),
}

/// What waits for the model to take it: the newest reading of each source, and every change.
struct Held<P: Program> {
    /// The number the next message takes, which puts the two parts back in the order they came.
    next: u64,
    readings: BTreeMap<Source<P::Slot>, (u64, P::Msg)>,
    changes: Vec<(u64, P::Msg)>,
}

impl<P: Program> Held<P> {
    const fn new() -> Self {
        Self {
            next: 0,
            readings: BTreeMap::new(),
            changes: Vec::new(),
        }
    }

    fn is_empty(&self) -> bool {
        self.readings.is_empty() && self.changes.is_empty()
    }

    fn push(&mut self, msg: P::Msg) {
        let at = self.next;
        self.next += 1;
        match P::holds(&msg) {
            Some(source) => {
                // A change that came after the waiting reading stepped against it, so it keeps its
                // place among the changes; only a reading with no change since is replaced.
                if let Some(old) = self.readings.insert(source, (at, msg))
                    && self.changes.last().is_some_and(|(last, _)| *last > old.0)
                {
                    self.changes.push(old);
                    self.changes.sort_by_key(|(at, _)| *at);
                }
            }
            None => self.changes.push((at, msg)),
        }
    }

    /// The held messages in the order they came, a replaced reading gone.
    fn in_order(&self) -> Vec<&P::Msg> {
        let mut all: Vec<&(u64, P::Msg)> =
            self.readings.values().chain(self.changes.iter()).collect();
        all.sort_by_key(|(at, _)| *at);
        all.into_iter().map(|(_, msg)| msg).collect()
    }

    fn clear(&mut self) {
        self.readings.clear();
        self.changes.clear();
    }
}

/// What the held readings reach together.
struct Ahead<P: Program> {
    model: P::Model,
    view: Node<P::Msg>,
    effects: Vec<P::Effect>,
}

pub struct Runtime<P: Program> {
    model: P::Model,
    painter: Painter<P::Msg>,
    /// What the host listens to: the subscriptions of the model as of the last frame.
    active: Subs<P::Slot, P::Sub>,
    /// The view the painter last drew, which a reading is held against.
    shown: Node<P::Msg>,
    /// The keyed rows in view, as the host last reported them.
    window: Window,
    /// What waits: a reading is a whole state of its source, so the newest of each source stands for
    /// the rest; an effect's answer or a stream's frame is a change, so none is dropped or passed over.
    held: Held<P>,
    /// What the held readings do to the window, as of the last step; `Taken` while none is held.
    gate: Still,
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
    /// Neither of the others: a reading.
    Reading,
    /// The answer to an ask the person's own step made, or a state only the person's own writes made.
    Asked,
    /// The first message of a source: the page's load.
    Load,
}

/// Whose the frame of a message from outside is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "host", derive(prodrome_json::FromJson))]
pub enum Whose {
    /// The answer to an ask of the person's step or to a write of theirs, or a message read at a state that includes or
    /// ends a pending write: the asks of the frame are the person's too.
    Person,
    /// Not the person's: a reading, an answer, or a load.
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
            effects,
        };
        (
            Self {
                model,
                painter,
                active: next,
                shown,
                window: Window::default(),
                held: Held::new(),
                gate: Still::Taken,
                writes: VecDeque::new(),
            },
            frame,
        )
    }

    pub fn model(&self) -> &P::Model {
        &self.model
    }

    /// The keyed rows in view, as last reported.
    pub fn window(&self) -> &Window {
        &self.window
    }

    pub fn active(&self) -> &Subs<P::Slot, P::Sub> {
        &self.active
    }

    pub fn send(&mut self, msg: P::Msg) -> Sent<P> {
        let Stepped {
            patches,
            subs,
            effects,
        } = self.advance(msg);
        Frame {
            patches: patch::encode(&patches),
            subs,
            effects,
        }
    }

    /// The patches and effects of a step, for a reader that does not look at the subscriptions.
    pub fn step(&mut self, msg: P::Msg) -> (Vec<Patch>, Vec<P::Effect>) {
        let Stepped {
            patches, effects, ..
        } = self.advance(msg);
        (patches, effects)
    }

    pub fn advance(&mut self, msg: P::Msg) -> Stepped<P> {
        let effects = P::update(&mut self.model, msg);
        let view = P::view(&self.model);
        self.draw(view, effects)
    }

    /// Draws `view`, the view of the model as it now stands.
    fn draw(&mut self, view: Node<P::Msg>, effects: Vec<P::Effect>) -> Stepped<P> {
        self.shown = view;
        let patches = self.painter.paint(self.shown.clone());
        let next = P::subscriptions(&self.model);
        let subs = self.active.diff(&next);
        self.active = next;
        Stepped {
            patches,
            subs,
            effects,
        }
    }

    /// The view drawn from nothing, which a painted DOM must equal when no control is busy: the
    /// busy mark belongs to the host, not to the view.
    #[must_use]
    pub fn fresh(&self) -> Vec<u8> {
        patch::encode(&Painter::start(P::view(&self.model)).1)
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
    pub fn event(&mut self, id: u32, on: On, words: String) -> Option<(Sent<P>, Sent<P>)>
    where
        P::Model: Clone,
    {
        let msg = self.painter.message(id, on, words)?;
        Some(self.own(msg))
    }
}

/// A step with nothing to show.
fn quiet<P: Program>() -> Sent<P> {
    Frame {
        patches: Vec::new(),
        subs: Vec::new(),
        effects: Vec::new(),
    }
}

impl<P: Program<Model: Clone>> Runtime<P> {
    /// A reading: a host message the person did not make. What waits goes through in the order it
    /// came, a reading replaced by a newer one of its source, when the model it would reach leaves
    /// the window as it was. Until then nothing is drawn or asked.
    pub fn reading(&mut self, msg: P::Msg) -> Sent<P> {
        self.held.push(msg);
        self.after(quiet::<P>())
    }

    /// The answer to an effect of the person's own step: the person asked, so a move is expected.
    /// The held readings go through first, in order, and the answer after them, as one frame.
    pub fn answer(&mut self, msg: P::Msg) -> Sent<P> {
        self.held.push(msg);
        self.flush()
    }

    /// Whether `msg`, after the readings that wait, answers one of the writes the model sealed.
    fn answers(&self, msg: &P::Msg) -> bool {
        let unanswered = P::unanswered(&self.model);
        if unanswered.is_empty() {
            return false;
        }
        let mut model = self.model.clone();
        for msg in self.held.in_order().into_iter().chain([msg]) {
            P::update(&mut model, msg.clone());
        }
        !unanswered.is_subset(&P::unanswered(&model))
    }

    /// A message from outside, as the host heard it: a reading, unless the person asked for it, it is a load, the
    /// state it was read at includes or ends a write of the person's pending for its source, or it answers a write the
    /// model sealed. Those go through at once, behind the readings that wait.
    pub fn hear(&mut self, msg: P::Msg, hearing: Hearing, covered: &Covered) -> (Sent<P>, Whose) {
        let source = P::holds(&msg);
        let speaks = self
            .pending(source.as_ref())
            .any(|name| covered.includes.contains(name) || covered.ends.contains(name));
        let whose = match hearing {
            Hearing::Reading | Hearing::Load if !speaks && !self.answers(&msg) => Whose::Outside,
            Hearing::Asked | Hearing::Reading | Hearing::Load => Whose::Person,
        };
        for write in &mut self.writes {
            if covered.ends.contains(&write.name) {
                write.ended.insert(source.clone());
            }
        }
        let frame = match (hearing, whose) {
            (Hearing::Reading, Whose::Outside) => self.reading(msg),
            (Hearing::Asked | Hearing::Load, _) | (Hearing::Reading, Whose::Person) => {
                self.answer(msg)
            }
        };
        (frame, whose)
    }

    /// The person wrote `name`, on this page or another, and `read` is what the last state heard from each source
    /// holds of it: the write is pending for a source until a state of that source ends it. A state already heard that
    /// includes or ends it is the person's, so what waits goes through.
    pub fn pend(
        &mut self,
        name: ObjectKey,
        read: impl IntoIterator<Item = (Option<Source<P::Slot>>, Covered)>,
    ) -> (Sent<P>, Whose) {
        let known = self.writes.iter().position(|write| write.name == name);
        if let Some(write) = known.and_then(|at| self.writes.remove(at)) {
            self.writes.push_back(write);
            return (quiet::<P>(), Whose::Outside);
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
        let frame = match whose {
            Whose::Person => self.flush(),
            Whose::Outside => quiet::<P>(),
        };
        (frame, whose)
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

    /// A step of the person's own, never held, and then the readings it lets through, if any, as a
    /// frame of their own: what they ask is not what the person asked.
    pub fn own(&mut self, msg: P::Msg) -> (Sent<P>, Sent<P>) {
        let frame = self.send(msg);
        (frame, self.after(quiet::<P>()))
    }

    /// The held readings, in order, taken whatever they move.
    pub fn apply(&mut self) -> Sent<P> {
        self.flush()
    }

    /// How many rows the held readings would change together; none when nothing waits.
    #[must_use]
    pub fn waiting(&self) -> u32 {
        match self.gate {
            Still::Waiting { rows } => rows,
            Still::Taken => 0,
        }
    }

    /// The rows in view are those the painted elements `ids` name.
    pub fn look(&mut self, ids: &[u32]) -> Sent<P> {
        self.window = self.painter.window(ids);
        self.after(quiet::<P>())
    }

    /// Where every held reading, in order, would take the program: the model, its one view, and
    /// the effects the readings ask. `None` when nothing is held, which reaches no other model.
    fn ahead(&self) -> Option<Ahead<P>> {
        if self.held.is_empty() {
            return None;
        }
        let mut model = self.model.clone();
        let effects = self
            .held
            .in_order()
            .into_iter()
            .flat_map(|msg| P::update(&mut model, msg.clone()))
            .collect();
        let view = P::view(&model);
        Some(Ahead {
            model,
            view,
            effects,
        })
    }

    /// Goes to `ahead` as one frame: the held readings are through.
    fn take(&mut self, ahead: Ahead<P>) -> Sent<P> {
        self.held.clear();
        self.model = ahead.model;
        let Stepped {
            patches,
            subs,
            effects,
        } = self.draw(ahead.view, ahead.effects);
        Frame {
            patches: patch::encode(&patches),
            subs,
            effects,
        }
    }

    /// Sends every held reading, in order, as one frame.
    fn flush(&mut self) -> Sent<P> {
        self.gate = Still::Taken;
        self.ahead()
            .map_or_else(quiet::<P>, |ahead| self.take(ahead))
    }

    /// `frame`, and the held readings' if what the person did or saw lets them through now: the
    /// view they reach keeps the window as it was.
    fn after(&mut self, mut frame: Sent<P>) -> Sent<P> {
        let Some(ahead) = self.ahead() else {
            self.gate = Still::Taken;
            return frame;
        };
        self.gate = still(&self.shown, &ahead.view, &self.window);
        if self.gate == Still::Taken {
            let more = self.take(ahead);
            frame.patches.extend(more.patches);
            frame.subs.extend(more.subs);
            frame.effects.extend(more.effects);
        }
        frame
    }
}
