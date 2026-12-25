use serde::Serialize;
use ts_rs::TS;
use viewtree::Scroll;
use viewtree::Whose;
use viewtree::asks::{Answerable, Answerer, Handle};

use crate::kept::{Name, Root};
use crate::never::Never;
use crate::slot::Slot;

/// How soon a screen reader says words: when it has finished what it is saying, or now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
pub enum Politeness {
    Polite,
    Assertive,
}

/// What a toast tells. The host announces an `Error` assertively and any other kind politely.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
pub enum ToastKind {
    Info,
    Error,
}

/// What a page asks the host to do once. `A` names the asks, `P` is what a POST carries, and `X`
/// holds the effects only one application's host performs (`Other`), so that the host's common
/// verbs stay one vocabulary beside them.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(tag = "type")]
#[ts(concrete(P = Never))]
pub enum Effect<A, P, X> {
    /// Ask the box the same question again; the answer comes through `ask`.
    Again {
        ask: A,
        path: String,
    },
    /// HTML the box rendered, kept under its block's key.
    Rendered {
        pairs: Vec<(String, String)>,
    },
    Get {
        ask: A,
        path: String,
    },
    Post {
        ask: A,
        path: String,
        #[ts(type = "unknown")]
        body: P,
    },
    /// Keep `roots` on this device, and no longer the roots called `instead`, as one write: all of it or nothing.
    /// `Input::Kept` answers through `ask` once it is done or cannot be. What no root rests on any more is removed.
    /// `whose` says what the things are: the person's own, or from outside, as what another sent. The host names a
    /// thing of the person's to the pages as a write of theirs.
    Keep {
        ask: A,
        whose: Whose,
        roots: Vec<Root>,
        instead: Vec<Name>,
    },
    /// Forget all this device keeps for the page. Each tab then starts again; where the browser refuses, no tab does, and
    /// `Input::Kept` answers why through `ask`. A page that could keep nothing starts again too, unless a database is
    /// there and cannot be removed.
    Forget {
        ask: A,
    },
    /// Answered with the instant in epoch ms, `after` ms from now.
    Timer {
        ask: A,
        after: u32,
    },
    /// Focus the field marked `data-field` after this step's patches, caret at the end.
    Focus {
        field: String,
    },
    /// Applied in the frame after this step's patches, unless the reader moved it since.
    Scroll {
        to: Scroll,
    },
    Copy {
        text: String,
    },
    Go {
        href: String,
    },
    /// Leave the app for a path the box serves, as a document load.
    Leave {
        href: String,
    },
    /// Go in place of this page, so Back skips it.
    Replace {
        href: String,
    },
    Back {
        fallback: String,
    },
    Toast {
        words: String,
        kind: ToastKind,
    },
    /// Say words to a screen reader, and show nothing. The same words twice in a row are said once, until the
    /// reader acts again.
    Announce {
        words: String,
        politeness: Politeness,
    },
    /// A performance mark, after the layout of this step's patches.
    Mark {
        name: String,
    },
    /// Let this page's tile go.
    Release,
    /// An effect of the application's own, spelled as its own tagged sum.
    #[serde(untagged)]
    Other(X),
}

/// The asks an application's own effects name, which [`Effect::map`] maps as it maps the rest.
pub trait Asks<A, B> {
    /// The same effects with each ask `f` names.
    type Mapped;

    fn map(self, f: &mut impl FnMut(A) -> B) -> Self::Mapped;
}

impl<A, P, X> Effect<A, P, X> {
    /// The effect with each ask `f` names.
    pub fn map<B>(self, mut f: impl FnMut(A) -> B) -> Effect<B, P, X::Mapped>
    where
        X: Asks<A, B>,
    {
        match self {
            Effect::Again { ask, path } => Effect::Again { ask: f(ask), path },
            Effect::Rendered { pairs } => Effect::Rendered { pairs },
            Effect::Get { ask, path } => Effect::Get { ask: f(ask), path },
            Effect::Post { ask, path, body } => Effect::Post {
                ask: f(ask),
                path,
                body,
            },
            Effect::Keep {
                ask,
                whose,
                roots,
                instead,
            } => Effect::Keep {
                ask: f(ask),
                whose,
                roots,
                instead,
            },
            Effect::Forget { ask } => Effect::Forget { ask: f(ask) },
            Effect::Timer { ask, after } => Effect::Timer { ask: f(ask), after },
            Effect::Focus { field } => Effect::Focus { field },
            Effect::Scroll { to } => Effect::Scroll { to },
            Effect::Copy { text } => Effect::Copy { text },
            Effect::Go { href } => Effect::Go { href },
            Effect::Leave { href } => Effect::Leave { href },
            Effect::Replace { href } => Effect::Replace { href },
            Effect::Back { fallback } => Effect::Back { fallback },
            Effect::Toast { words, kind } => Effect::Toast { words, kind },
            Effect::Announce { words, politeness } => Effect::Announce { words, politeness },
            Effect::Mark { name } => Effect::Mark { name },
            Effect::Release => Effect::Release,
            Effect::Other(own) => Effect::Other(own.map(&mut f)),
        }
    }
}

/// The effect as the host reads it: each ask as the handle `ask` gives its slot.
pub fn told<H, A, S, P, X: Asks<A, Handle>>(
    effect: Effect<A, P, X>,
    mut ask: impl FnMut(Slot<H, A, S>) -> Handle,
) -> Effect<Handle, P, X::Mapped> {
    effect.map(|a| ask(Slot::Asked(a)))
}

impl<P, X> Answerable for Effect<Handle, P, X> {
    fn answerer(&self) -> Option<Answerer> {
        match self {
            Effect::Timer { ask, .. } => Some(Answerer::Clock(*ask)),
            Effect::Keep {
                ask,
                whose: Whose::Person,
                ..
            } => Some(Answerer::Keeping(*ask)),
            Effect::Keep {
                whose: Whose::Outside,
                ..
            }
            | Effect::Again { .. }
            | Effect::Rendered { .. }
            | Effect::Get { .. }
            | Effect::Post { .. }
            | Effect::Forget { .. }
            | Effect::Focus { .. }
            | Effect::Scroll { .. }
            | Effect::Copy { .. }
            | Effect::Go { .. }
            | Effect::Leave { .. }
            | Effect::Replace { .. }
            | Effect::Back { .. }
            | Effect::Toast { .. }
            | Effect::Announce { .. }
            | Effect::Mark { .. }
            | Effect::Release
            | Effect::Other(_) => None,
        }
    }
}

impl<A: Ord + Clone, P, X> viewtree::page::Asking for Effect<A, P, X> {
    type Ask = A;
}
