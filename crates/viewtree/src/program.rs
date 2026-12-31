//! A program (one model, one pure `update`, a view of the model, the sources it listens to) and the
//! runtime that steps it.

use std::borrow::Cow;
use std::collections::{BTreeSet, VecDeque};

use crate::node::{Node, On};
use crate::paint::Painter;
use crate::patch::{self, Patch};
use crate::state::ObjectKey;
use crate::still::{
    Around, Kept, News, Path, Still, Window, added, count, hold, keep, retold, rewritten, still,
    withheld,
};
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
    /// The source `msg` is a whole reading of, if it is one. A write of the person's is pending for each source until
    /// a reading of that source ends it ([`Runtime::pend`]). A program whose sources all say changes leaves this as it
    /// is.
    fn holds(_msg: &Self::Msg) -> Option<Source<Self::Slot>> {
        None
    }
    /// What the model knows of the writes that it sealed itself. A message that takes one out of
    /// [`Sealed::unanswered`] answers the person, so what it rewrites on a row shows at once, on that row, which keeps
    /// its key. The rows that it brings wait as those of any reading do, unless it adds one to [`Sealed::refused`]: that
    /// takes the person's step back, and the page shows it at once with all that it brings. A program that says of a
    /// write when it reached somebody keeps it unanswered until then. A program that seals nothing, or whose host writes
    /// for it ([`Runtime::pend`]), leaves this as it is.
    fn sealed(_model: &Self::Model) -> Sealed {
        Sealed::default()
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

impl<P: Program> Stepped<P> {
    fn printed(self) -> Sent<P> {
        Frame {
            patches: patch::encode(&self.patches),
            subs: self.subs,
            effects: self.effects,
        }
    }
}

/// The writes a model sealed itself, as it knows them: what the store of record has not yet said of, and what it said
/// no to. A [`Live`](crate::live::Live) gives its own ([`Live::sealed`](crate::live::Live::sealed)).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Sealed {
    /// The writes that the store of record has neither taken nor refused.
    pub unanswered: BTreeSet<ObjectKey>,
    /// The writes that it refused.
    pub refused: BTreeSet<ObjectKey>,
}

impl Sealed {
    /// The writes of two parts of one model.
    #[must_use]
    pub fn and(mut self, other: Self) -> Self {
        self.unanswered.extend(other.unanswered);
        self.refused.extend(other.refused);
        self
    }
}

/// A source of readings: one of the program's slots, or the context the host tells it, which no
/// handle names.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Source<S> {
    Context,
    Slot(S),
}

/// Which model the lists of the page are a view of. The rest of a drawn page is always of the model now.
enum Picture<M, Msg> {
    /// The model now.
    Now,
    /// An older one: the view of the model now would change `rows` rows and move one that is in view. The page lacks
    /// `new` of them.
    Behind {
        model: M,
        rows: u32,
        new: u32,
        /// The rows that stand where the view of `model` has them and read otherwise: as an answer to a write of the
        /// person's left them, until a step of theirs changes one.
        told: Kept<Msg>,
    },
    /// The model now, which nobody looks at, so its view is not built. The painter keeps the view the page had when
    /// it was hidden.
    Hidden(Owed<M>),
}

/// What a hidden page has to do when it is shown.
enum Owed<M> {
    /// Nothing: the painted view is of the model now.
    Nothing,
    /// To draw the model now, which adds no row that is new to the reader and not told.
    View,
    /// To draw the model now, and to tell the reader of the rows that the painted view lacks.
    SincePage,
    /// To draw the model now, and to tell the reader of the rows that the view of this model and the painted view lack.
    Since(M),
}

/// The rows of `newest` that came since `before` and that `page` lacks: a row the reader had is not new to them, also
/// when it left and came back.
fn came<M: Clone>(before: &Node<M>, page: &Node<M>, newest: &Node<M>) -> BTreeSet<Path> {
    &added(before, newest) & &added(page, newest)
}

/// The told rows that a step of the person's changes on their page, from the view of `older` to that of `seen`.
fn changed<P: Program>(older: &P::Model, seen: &P::Model, told: &Kept<P::Msg>) -> BTreeSet<Path> {
    if told.is_empty() {
        return BTreeSet::new();
    }
    let changed = rewritten(&P::view(older), &P::view(seen)).into_iter();
    changed.filter(|path| told.contains_key(path)).collect()
}

pub struct Runtime<P: Program> {
    /// Every message so far, folded.
    model: P::Model,
    picture: Picture<P::Model, P::Msg>,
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
    /// The answer to an ask the person's own step made: no row it draws is news. Where the older model drops what
    /// it does to the rows, it brings what waited with it, which is news.
    Asked,
    /// A state that only the person's own steps changed, or what their device says of the page: a row of somebody else's
    /// that waited is news still.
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
    /// theirs, a move of the address, what their device says of the page, a reading of what they alone changed, or a
    /// message read at a state that includes or ends a pending write. The asks of the frame are the person's too, but
    /// for a timer's where the message came through an ask.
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
            effects,
        };
        (
            Self {
                model,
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

    /// The model the lists of the page are a view of; for a hidden page, of the view it is shown with.
    pub fn seen(&self) -> &P::Model {
        match &self.picture {
            Picture::Now | Picture::Hidden(_) => &self.model,
            Picture::Behind { model, .. } => model,
        }
    }

    /// How many rows the view of the model now would change; none when that is the view on the page.
    #[must_use]
    pub fn waiting(&self) -> u32 {
        match self.picture {
            Picture::Now | Picture::Hidden(_) => 0,
            Picture::Behind { rows, .. } => rows,
        }
    }

    /// What the reader is told of what they cannot see. A hidden page counts what came while it was hidden when it is
    /// shown.
    #[must_use]
    pub fn news(&self) -> News {
        let unseen = count(self.unseen.len());
        match self.picture {
            Picture::Behind { rows, new: 0, .. } if unseen == 0 => News::Changed { rows },
            Picture::Now | Picture::Hidden(_) if unseen == 0 => News::None,
            Picture::Now | Picture::Hidden(_) => News::New { rows: unseen },
            Picture::Behind { new, .. } => News::New {
                rows: unseen.saturating_add(new),
            },
        }
    }

    /// The element of the first new row the page draws out of view, for the host to take the reader to. It is told from
    /// then on, so a row that can never come into view does not hold the ones after it back.
    pub fn next_new(&mut self) -> Option<u32> {
        let mut rows = self.rows().into_iter();
        let (id, path) = rows.find(|(_, path)| self.unseen.contains(path))?;
        self.unseen.remove(&path);
        Some(id)
    }

    /// Every row the page draws that is in no other row, in document order: the id of its element and its path.
    #[must_use]
    pub fn rows(&self) -> Vec<(u32, Path)> {
        self.painter.rows()
    }

    /// The rows of a view of the model now, in document order: what [`Runtime::rows`] reads once nothing waits.
    #[must_use]
    pub fn model_rows(&self) -> Vec<Path> {
        let (painter, _) = Painter::start(P::view(&self.model));
        painter.rows().into_iter().map(|row| row.1).collect()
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
        (patches, effects)
    }

    pub fn advance(&mut self, msg: P::Msg) -> Stepped<P> {
        let effects = P::update(&mut self.model, msg);
        let patches = self.now();
        self.stepped(patches, effects)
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

    /// Draws the model now on a page that somebody looks at, and the reader is told of what that adds.
    fn let_in(&mut self) -> Vec<Patch> {
        match self.picture {
            Picture::Now | Picture::Hidden(_) => Vec::new(),
            Picture::Behind { .. } => self.now_since(&self.shown.clone()),
        }
    }

    /// Draws the model now, and the reader is told of what that adds to `before`.
    fn now_since(&mut self, before: &Node<P::Msg>) -> Vec<Patch> {
        let patches = self.now();
        self.tell(before);
        patches
    }

    /// The step that drew `patches` and asked `effects`, with what takes the listeners to the model's.
    fn stepped(&mut self, patches: Vec<Patch>, effects: Vec<P::Effect>) -> Stepped<P> {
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
        patch::encode(&Painter::start(self.page()).1)
    }

    /// What the page shows, a function of the two models; for a hidden page, what it showed last.
    fn page(&self) -> Node<P::Msg> {
        match &self.picture {
            Picture::Now => P::view(&self.model),
            Picture::Behind { model, told, .. } => {
                hold(&retold(&P::view(model), told), &P::view(&self.model))
            }
            Picture::Hidden(_) => self.shown.clone(),
        }
    }

    /// Nobody looks at the page until [`Runtime::apply`]. The model takes each message as before, and no view is built
    /// for a reading.
    pub fn hide(&mut self) {
        let owed = match std::mem::replace(&mut self.picture, Picture::Now) {
            Picture::Now => Owed::Nothing,
            Picture::Behind { .. } => Owed::SincePage,
            Picture::Hidden(owed) => owed,
        };
        self.picture = Picture::Hidden(owed);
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

impl<P: Program<Model: Clone>> Runtime<P> {
    /// What a hidden page owes once its model takes a message heard as `hearing`. The rows of a reading are news. Those
    /// of any other message are not, so what is news by then is told first: that builds a view for a message that
    /// follows a reading, and none for the readings.
    fn owe(&mut self, hearing: Hearing) {
        let Picture::Hidden(owed) = &self.picture else {
            return;
        };
        let owed = match (hearing, owed) {
            (Hearing::Reading, Owed::Nothing | Owed::SincePage) => Owed::SincePage,
            (Hearing::Reading, Owed::View) => Owed::Since(self.model.clone()),
            (Hearing::Reading, Owed::Since(_)) => return,
            (Hearing::Asked | Hearing::Own | Hearing::Load, owed) => {
                let arrived = match owed {
                    Owed::Nothing | Owed::View => BTreeSet::new(),
                    Owed::SincePage => added(&self.shown, &P::view(&self.model)),
                    Owed::Since(model) => came(&P::view(model), &self.shown, &P::view(&self.model)),
                };
                self.unseen.extend(arrived);
                Owed::View
            }
        };
        self.picture = Picture::Hidden(owed);
    }

    /// Draws the model now if that leaves the rows in view as the view of `seen` has them; else the lists stay
    /// those of `seen`. The rest of the page is of the model now either way, so it is there when the rows are weighed.
    /// The rows of `anew` are told as the model reads them now, and those told before stay as they read then.
    fn weigh(&mut self, seen: P::Model, anew: &BTreeSet<Path>) -> Vec<Patch> {
        let (older, mut told) = match &self.picture {
            // The view of `seen` is on the page already.
            Picture::Now => (Cow::Borrowed(&self.shown), Kept::new()),
            Picture::Behind { told, .. } => (Cow::Owned(P::view(&seen)), told.clone()),
            Picture::Hidden(_) => return Vec::new(),
        };
        let now = P::view(&self.model);
        keep(&mut told, &now, anew);
        let shown = hold(&retold(&older, &told), &now);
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
                    rows,
                    new,
                    told,
                };
                self.paint(shown)
            }
        }
    }

    /// A message from outside, as the host heard it. An answer to what the person asked, a move of the address, what
    /// the person alone changed, and a source's first message are shown at once and let in nothing else, as a step of
    /// the person's own does. But where the older model drops what the answer to an ask of theirs does to the rows, the
    /// page shows the model now. Any other is a reading: the model takes it and its effects go, and the page shows it
    /// when that leaves the rows in view as they were. A reading that answers a write the model sealed
    /// ([`Sealed::unanswered`]) is one too, and the rows that it rewrote are told at once, where they stand, as it left
    /// them. But one that refuses such a write ([`Sealed::refused`]) is shown at once, with all that it brings. A state
    /// that includes or ends a write of theirs pending for its source then shows all that waited, as
    /// [`apply`](Self::apply) does.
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
        let sealed = |model: &P::Model| match hearing {
            Hearing::Asked | Hearing::Own => Sealed::default(),
            Hearing::Reading | Hearing::Load => P::sealed(model),
        };
        let before = sealed(&self.model);
        let answers = |model: &P::Model| !before.unanswered.is_subset(&sealed(model).unanswered);
        let (effects, mut patches, answers) = match (&self.picture, hearing) {
            (Picture::Hidden(_), _) => {
                self.owe(hearing);
                let effects = P::update(&mut self.model, msg);
                (effects, Vec::new(), answers(&self.model))
            }
            (Picture::Behind { model, .. }, Hearing::Asked) => {
                let older = model.clone();
                let was = P::view(&self.model);
                let effects = P::update(&mut self.model, msg.clone());
                let patches = self.answered(older, &was, msg);
                (effects, patches, answers(&self.model))
            }
            (Picture::Behind { .. }, Hearing::Own) => {
                // The paint drops those that the message does not draw.
                self.unseen
                    .extend(added(&self.shown, &P::view(&self.model)));
                let effects = P::update(&mut self.model, msg.clone());
                let patches = self.both(msg);
                (effects, patches, answers(&self.model))
            }
            (Picture::Now, Hearing::Asked | Hearing::Own | Hearing::Load)
            | (Picture::Behind { .. }, Hearing::Load) => {
                let effects = P::update(&mut self.model, msg.clone());
                let patches = self.both(msg);
                (effects, patches, answers(&self.model))
            }
            // No row is in view, so no reading can move one: `weigh` would take the model now, whatever
            // the older one is, and none is kept for it.
            (Picture::Now | Picture::Behind { .. }, Hearing::Reading)
                if self.window.rows.is_empty() =>
            {
                let before = self.shown.clone();
                let effects = P::update(&mut self.model, msg);
                let patches = self.now_since(&before);
                (effects, patches, answers(&self.model))
            }
            (Picture::Now | Picture::Behind { .. }, Hearing::Reading) => {
                let was = (!before.unanswered.is_empty()).then(|| P::view(&self.model));
                let seen = self.seen().clone();
                let effects = P::update(&mut self.model, msg.clone());
                let answers = answers(&self.model);
                // The person's step is taken back. It may bring rows of somebody else's with it.
                let patches = if sealed(&self.model).refused.is_subset(&before.refused) {
                    let rewritten = was
                        .filter(|_| answers)
                        .map(|was| rewritten(&was, &P::view(&self.model)));
                    self.weigh(seen, &rewritten.unwrap_or_default())
                } else {
                    let before = self.shown.clone();
                    let patches = self.both(msg);
                    self.tell(&before);
                    patches
                };
                (effects, patches, answers)
            }
        };
        if speaks {
            patches.extend(self.let_in());
        }
        let whose = match hearing {
            Hearing::Asked | Hearing::Own => Whose::Person,
            Hearing::Reading | Hearing::Load if answers || speaks => Whose::Person,
            Hearing::Reading | Hearing::Load => Whose::Outside,
        };
        (self.stepped(patches, effects).printed(), whose)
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
            Whose::Person => patch::encode(&self.let_in()),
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
        self.owe(Hearing::Own);
        let effects = P::update(&mut self.model, msg.clone());
        let patches = self.both(msg);
        self.stepped(patches, effects).printed()
    }

    /// Shows what `msg`, which the model has taken, does to the page the person looks at. Its effects are the model's
    /// to ask.
    fn both(&mut self, msg: P::Msg) -> Vec<Patch> {
        match &self.picture {
            Picture::Now => self.now(),
            Picture::Hidden(_) => Vec::new(),
            Picture::Behind { model, told, .. } => {
                let mut seen = model.clone();
                drop(P::update(&mut seen, msg));
                let anew = changed::<P>(model, &seen, told);
                self.weigh(seen, &anew)
            }
        }
    }

    /// Shows the answer `msg` to what the person asked, on a page that holds the lists of `older`. The model has taken
    /// it, and its view was `was`. An ask that was made from what waits names what the older model does not know, so
    /// that model may drop the answer. The page shows the model now where it would lack what the answer does to the
    /// rows of that model.
    fn answered(&mut self, older: P::Model, was: &Node<P::Msg>, msg: P::Msg) -> Vec<Patch> {
        let now = P::view(&self.model);
        let mut told = match &self.picture {
            Picture::Behind { told, .. } => told.clone(),
            Picture::Now | Picture::Hidden(_) => Kept::new(),
        };
        let view = P::view(&older);
        let page = retold(&view, &told);
        let mut seen = older.clone();
        drop(P::update(&mut seen, msg));
        let anew = changed::<P>(&older, &seen, &told);
        keep(&mut told, &now, &anew);
        let newest = Around {
            before: was,
            after: &now,
        };
        let next = P::view(&seen);
        let older = Around {
            before: &page,
            after: &retold(&next, &told),
        };
        if !withheld(&newest, &older) {
            return self.weigh(seen, &anew);
        }
        self.unseen.extend(added(&self.shown, was));
        self.now()
    }

    /// Shows the model now, whatever that moves; the patches. Somebody looks at the page from now on, if it was hidden.
    pub fn apply(&mut self) -> Vec<u8> {
        let patches = match std::mem::replace(&mut self.picture, Picture::Now) {
            Picture::Now | Picture::Hidden(Owed::Nothing) => Vec::new(),
            Picture::Hidden(Owed::View) => self.now(),
            Picture::Behind { .. } | Picture::Hidden(Owed::SincePage) => {
                self.now_since(&self.shown.clone())
            }
            Picture::Hidden(Owed::Since(model)) => {
                let page = self.shown.clone();
                let patches = self.now();
                self.unseen
                    .extend(came(&P::view(&model), &page, &self.shown));
                patches
            }
        };
        patch::encode(&patches)
    }

    /// The rows in view are those the painted elements `ids` name, and the browser keeps `anchor` in its place
    /// ([`Painter::window`]); the patches of what this lets the page show.
    pub fn look(&mut self, anchor: Option<u32>, ids: &[u32]) -> Vec<u8> {
        self.window = self.painter.window(anchor, ids);
        for path in self.window.paths() {
            self.unseen.remove(path);
        }
        match &self.picture {
            Picture::Now | Picture::Hidden(_) => Vec::new(),
            Picture::Behind { model, .. } => {
                let patches = self.weigh(model.clone(), &BTreeSet::new());
                patch::encode(&patches)
            }
        }
    }
}
