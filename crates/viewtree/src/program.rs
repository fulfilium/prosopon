//! A program (one model, one pure `update`, a view of the model, the sources it listens to) and the
//! runtime that steps it.

use std::collections::BTreeSet;

use crate::node::{Node, On};
use crate::paint::Painter;
use crate::patch::{self, Patch};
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
    /// What ties an act of the person's to what comes back from it: a value the program makes (a
    /// request number), carried by the effect and named again by the reading that settles it. A
    /// program whose acts are answered by their own asks and nothing else says `Infallible`.
    type Cause: Ord + Clone;

    fn init(flags: Self::Flags) -> (Self::Model, Vec<Self::Effect>);
    /// `&mut` is a pure step here: nothing else holds the model.
    fn update(model: &mut Self::Model, msg: Self::Msg) -> Vec<Self::Effect>;
    fn view(model: &Self::Model) -> Node<Self::Msg>;
    /// The causes the world owes back for `effect`: the host will bring a reading that settles each.
    /// Read only for the effects of the person's own steps and of the readings that settle one.
    fn owes(_effect: &Self::Effect) -> Vec<Self::Cause> {
        Vec::new()
    }
    /// The causes `msg` settles, whether it took, refused or undid them: the program writes it down,
    /// the runtime never guesses it from what changed.
    fn settles(_msg: &Self::Msg) -> Vec<Self::Cause> {
        Vec::new()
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
    /// The readings that wait, oldest first: an effect's answer is a change, not a whole state,
    /// so none can be dropped or passed over.
    held: Vec<P::Msg>,
    /// What the held readings do to the window, as of the last step; `Taken` while none is held.
    gate: Still,
    /// The causes of the person's own steps that nothing has settled yet.
    owed: BTreeSet<P::Cause>,
}

/// What the host knows of a message from outside before the runtime reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hearing {
    /// Neither of the others: a reading.
    Reading,
    /// The answer to an ask the person's own step made.
    Asked,
    /// The first message of a source: the page's load.
    Load,
}

/// Whose the frame of a message from outside is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Whose {
    /// The answer to an ask of the person's step, or a message that settled a cause of it: the asks of the frame are
    /// the person's too.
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
                held: Vec::new(),
                gate: Still::Taken,
                owed: BTreeSet::new(),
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
    /// A reading: a host message the person did not make. Readings go through in the order they
    /// came: while any waits, a new one joins the end of the queue, and the queue goes through when
    /// the model it would reach leaves the window as it was. Until then nothing is drawn or asked.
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

    /// A message from outside, as the host heard it: a reading, unless the person asked for it, it
    /// is a load, or it settles a cause of the person's own step, and those go through at once,
    /// behind the readings that wait. A cause is settled once: its second message is a reading.
    pub fn hear(&mut self, msg: P::Msg, hearing: Hearing) -> (Sent<P>, Whose) {
        let settled = P::settles(&msg)
            .iter()
            .filter(|cause| self.owed.remove(cause))
            .count();
        let whose = match (hearing, settled) {
            (Hearing::Asked, _) | (_, 1..) => Whose::Person,
            (Hearing::Reading | Hearing::Load, 0) => Whose::Outside,
        };
        let frame = match (hearing, whose) {
            (Hearing::Reading, Whose::Outside) => self.reading(msg),
            (Hearing::Asked | Hearing::Load, _) | (Hearing::Reading, Whose::Person) => {
                self.answer(msg)
            }
        };
        if whose == Whose::Person {
            self.owe(&frame);
        }
        (frame, whose)
    }

    /// What the effects of a frame of the person's make the world owe.
    fn owe(&mut self, frame: &Sent<P>) {
        self.owed.extend(frame.effects.iter().flat_map(P::owes));
    }

    /// A step of the person's own, never held, and then the readings it lets through, if any, as a
    /// frame of their own: what they ask is not what the person asked.
    pub fn own(&mut self, msg: P::Msg) -> (Sent<P>, Sent<P>) {
        let frame = self.send(msg);
        self.owe(&frame);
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
            .iter()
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
