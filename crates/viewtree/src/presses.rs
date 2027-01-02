//! The law "every press answers": a handler of the drawn tree, stepped, either changes what is drawn or asks for an
//! effect. A press that does neither is silent, and the person who pressed it sees nothing happen.
//!
//! A press answers when some message its handler makes (for a sample of what the host would send, below) is answered:
//! `update` of a copy of the model returns an effect, or the painter, taken from the view of the model to the view of
//! the copy, patches something other than a `tabindex` (focus moving is not a change a person reads). A handler that
//! makes no message for any sample is not a press the kit can name, such as a key handler for a key it does not try, and
//! is left alone. A control drawn `disabled` or `aria-disabled` takes no press, so its handler is not one.

use std::fmt;

use crate::finger::{Finger, Phase};
use crate::node::{Attr, Element, Moment, Node, On, Picked, Place};
use crate::paint::Painter;
use crate::patch::Patch;
use crate::program::Program;
use crate::slid::Slid;
use crate::stroke::{Stroke, Struck};

/// A press that answers nothing: where its handler stands, what it is called, and which model it was found in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Silent {
    /// The name the caller gave the model.
    pub model: String,
    pub place: Place,
    /// The handler's element's `aria-label`, else its words, else its `title` or placeholder; empty when it has none.
    pub label: String,
    pub on: On,
}

impl fmt::Display for Silent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "in model `{}`, the {} handler at `{}`",
            self.model,
            self.on.dom(),
            self.place
        )?;
        if !self.label.is_empty() {
            write!(f, " (\"{}\")", self.label)?;
        }
        f.write_str(" changes nothing drawn and asks for no effect")
    }
}

/// The presses of each named model that do not answer.
pub fn silent_presses<'a, P: Program>(
    models: impl IntoIterator<Item = (&'a str, P::Model)>,
) -> Vec<Silent>
where
    P::Model: Clone,
{
    models
        .into_iter()
        .flat_map(|(name, model)| silent_presses_by(name, &model, P::view, P::update))
        .collect()
}

/// The same law over any state with a view and a step that tells what it asks for (a `Program`'s model, or a
/// component's state with its lent reading held by the closures).
pub fn silent_presses_by<S: Clone, M: Clone, T>(
    name: &str,
    state: &S,
    view: impl Fn(&S) -> Node<M>,
    step: impl Fn(&mut S, M) -> Vec<T>,
) -> Vec<Silent> {
    let answered = |msg: M| {
        let mut after = state.clone();
        !step(&mut after, msg).is_empty()
            || !Painter::start(view(state))
                .0
                .paint(view(&after))
                .iter()
                .all(focus_only)
    };
    let mut silent = Vec::new();
    view(state).elements(&mut |place, e| {
        let inert = [Attr::Disabled, Attr::AriaDisabled]
            .into_iter()
            .any(|a| attr(e, a).is_some());
        for listener in e.on.iter().filter(|_| !inert) {
            let msgs: Vec<M> = samples(listener.on(), e)
                .into_iter()
                .filter_map(|words| listener.answer(words))
                .collect();
            if !msgs.is_empty() && !msgs.into_iter().any(answered) {
                silent.push(Silent {
                    model: name.to_owned(),
                    place: place.clone(),
                    label: label(e),
                    on: listener.on(),
                });
            }
        }
    });
    silent
}

fn focus_only(patch: &Patch) -> bool {
    match patch {
        Patch::Set { name, .. } | Patch::Unset { name, .. } => *name == Attr::Tabindex.name(),
        Patch::Element { .. }
        | Patch::Text { .. }
        | Patch::Foreign { .. }
        | Patch::Retext { .. }
        | Patch::Reprop { .. }
        | Patch::Move { .. }
        | Patch::Remove { .. }
        | Patch::Listen { .. }
        | Patch::Unlisten { .. }
        | Patch::Block { .. }
        | Patch::Rekey { .. } => false,
    }
}

/// What the host would send for a handler of this kind. Two inputs, so a field that already holds one still hears the
/// other; both states of a toggle; the keys a page most often answers; one file; and for an intent, each one the
/// element's own tree names.
fn samples<M>(on: On, e: &Element<M>) -> Vec<String> {
    let words = |ws: &[&str]| ws.iter().map(|w| (*w).to_owned()).collect();
    match on {
        On::Click | On::Submit => words(&[""]),
        On::Press | On::Down => words(&["0"]),
        On::Input => words(&["x", "y"]),
        On::Toggle => words(&["1", ""]),
        On::Keydown => ["Enter", "Escape", "ArrowUp", "ArrowDown"]
            .map(|name| {
                crate::node::Key {
                    name: name.to_owned(),
                    ctrl: false,
                    meta: false,
                    shift: false,
                    words: String::new(),
                }
                .print()
            })
            .to_vec(),
        On::Stroke => Stroke::each().map(|s| Struck::once(s).print()).collect(),
        On::Fingers => [Phase::Landed, Phase::Moved, Phase::Lifted, Phase::Lost]
            .map(|phase| {
                Finger {
                    id: 0,
                    phase,
                    x: 1,
                    y: 1,
                    wide: 2,
                    high: 2,
                    moment: Moment(0),
                }
                .print()
            })
            .to_vec(),
        // An end, and where the browser puts it for a slider that names none.
        On::Slide => [(Attr::Min, 0), (Attr::Max, 100)]
            .map(|(end, unnamed)| {
                let at = attr(e, end).and_then(|n| n.parse().ok());
                Slid::Moves(at.unwrap_or(unnamed)).print()
            })
            .to_vec(),
        On::Files => vec![Picked::print(&[Picked {
            media: "text/plain".to_owned(),
            base64: String::new(),
            name: "a.txt".to_owned(),
        }])],
        On::Intent => {
            let mut intents = Vec::new();
            for kid in e.kids.nodes() {
                kid.elements(&mut |_, inner| {
                    intents.extend(attr(inner, Attr::Data("intent")));
                });
            }
            intents
        }
    }
}

fn attr<M>(e: &Element<M>, a: Attr) -> Option<String> {
    e.attrs
        .iter()
        .find(|(b, _)| *b == a)
        .map(|(_, v)| v.clone())
}

fn label<M>(e: &Element<M>) -> String {
    let words: String = e.kids.nodes().map(Node::words).collect();
    attr(e, Attr::AriaLabel)
        .or_else(|| Some(words).filter(|w| !w.is_empty()))
        .or_else(|| attr(e, Attr::Title))
        .or_else(|| attr(e, Attr::Placeholder))
        .unwrap_or_default()
}
