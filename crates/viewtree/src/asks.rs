//! The asks a program wrote, which its host never reads: the module keeps each ask and hands the
//! host a [`Handle`], and the host hands the handle back with the answer.

use prodrome_json::FromJson;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A number that stands for one ask in one [`Asks`].
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, FromJson, TS,
)]
pub struct Handle(pub u32);

/// What answers an ask, where the host has to know.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answerer {
    /// Time alone, so the answer says nothing that anybody did.
    Clock(Handle),
    /// The device, keeping something as the person's. A step that asks this has secured what the person did, so the
    /// control they pressed waits for nothing else the step asks.
    Keeping(Handle),
}

/// An effect as the host reads it.
pub trait Answerable {
    /// The ask this effect makes of one of [`Answerer`]'s, if it makes one.
    fn answerer(&self) -> Option<Answerer>;
}

/// A page with no effects tells its host nothing.
impl Answerable for () {
    fn answerer(&self) -> Option<Answerer> {
        None
    }
}

/// What a program calls an ask, for a host's log line, which must not print the ask's body.
pub trait Kinded {
    fn kind(&self) -> &'static str;
}

/// [`Kinded`] for an enum, from the names of its cases; a case left out does not compile.
#[macro_export]
macro_rules! kinded {
    ($ty:ty: $($case:ident),+ $(,)?) => {
        impl $crate::asks::Kinded for $ty {
            fn kind(&self) -> &'static str {
                match self {
                    $(Self::$case { .. } => stringify!($case),)+
                }
            }
        }
    };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Life {
    /// Answered once: its entry goes with the answer.
    Once,
    /// A source's that has delivered nothing the program took: its entry goes when the source
    /// stops, and each answer reaches the same ask.
    Silent,
    /// A source's that has delivered.
    Heard,
}

/// Which delivery through a handle this is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arrival {
    /// The answer to an ask answered once.
    Once,
    /// A source's first delivery that the program took: the page's load.
    First,
    /// Any later one.
    Later,
}

#[derive(Debug, Clone)]
struct Entry<K> {
    handle: Handle,
    ask: K,
    life: Life,
}

/// The asks a host's program wrote and its host has not finished with. An entry goes when its ask
/// is answered, when its source stops, when the host lets it go, and with the table. A page holds
/// a few dozen at most, so entries are a list.
#[derive(Debug, Clone)]
pub struct Asks<K> {
    next: u32,
    held: Vec<Entry<K>>,
}

impl<K> Default for Asks<K> {
    fn default() -> Self {
        Self {
            next: 0,
            held: Vec::new(),
        }
    }
}

impl<K: PartialEq + Clone> Asks<K> {
    fn fresh(&mut self, ask: K, life: Life) -> Handle {
        let handle = Handle(self.next);
        self.next += 1;
        self.held.push(Entry { handle, ask, life });
        handle
    }

    fn position(&self, handle: Handle) -> Option<usize> {
        self.held.iter().position(|entry| entry.handle == handle)
    }

    fn source(&self, ask: &K) -> Option<usize> {
        self.held
            .iter()
            .position(|entry| entry.life != Life::Once && entry.ask == *ask)
    }

    /// A new handle for an ask that is answered once, even where an equal ask is held.
    pub fn once(&mut self, ask: K) -> Handle {
        self.fresh(ask, Life::Once)
    }

    /// The handle of a source's ask, the same for equal asks while the source runs. A start on a
    /// slot that runs is a new run of its source, so its first delivery is a first again: the
    /// answer to what the run was started with, not a later hearing.
    pub fn subscribe(&mut self, ask: K) -> Handle {
        match self.source(&ask) {
            Some(at) => {
                self.held[at].life = Life::Silent;
                self.held[at].handle
            }
            None => self.fresh(ask, Life::Silent),
        }
    }

    /// The handle a source's ask had, which no longer names it; none if no such source runs.
    pub fn stop(&mut self, ask: &K) -> Option<Handle> {
        let at = self.source(ask)?;
        Some(self.held.remove(at).handle)
    }

    /// Lets go of an ask that is answered once, the first if equal ones are held, and says the
    /// handle it had; none if none is held.
    pub fn answered(&mut self, ask: &K) -> Option<Handle> {
        let mut held = self.held.iter();
        let at = held.position(|entry| entry.life == Life::Once && entry.ask == *ask)?;
        Some(self.held.remove(at).handle)
    }

    /// The ask `handle` stands for, and which delivery this is: an ask answered once is let go
    /// with it. None for a handle that stands for nothing now.
    pub fn resolve(&mut self, handle: Handle) -> Option<(K, Arrival)> {
        let at = self.position(handle)?;
        Some(match self.held[at].life {
            Life::Once => (self.held.remove(at).ask, Arrival::Once),
            Life::Silent => (self.held[at].ask.clone(), Arrival::First),
            Life::Heard => (self.held[at].ask.clone(), Arrival::Later),
        })
    }

    /// The program took what a source delivered, so the next delivery is not the first.
    pub fn took(&mut self, handle: Handle) {
        if let Some(at) = self.position(handle)
            && self.held[at].life == Life::Silent
        {
            self.held[at].life = Life::Heard;
        }
    }

    /// Let go an ask answered once that nothing will answer, as an effect the host dropped. A
    /// source's ask stays until its source stops.
    pub fn let_go(&mut self, handle: Handle) {
        if let Some(at) = self.position(handle)
            && self.held[at].life == Life::Once
        {
            self.held.remove(at);
        }
    }

    /// Whether `handle` stands for an ask now.
    #[must_use]
    pub fn holds(&self, handle: Handle) -> bool {
        self.position(handle).is_some()
    }

    /// How many handles stand for an ask now.
    #[must_use]
    pub fn live(&self) -> usize {
        self.held.len()
    }
}

impl<K: Kinded> Asks<K> {
    #[must_use]
    pub fn kind(&self, handle: Handle) -> Option<&'static str> {
        self.held
            .iter()
            .find(|entry| entry.handle == handle)
            .map(|entry| entry.ask.kind())
    }
}

/// No ask: a program that asks nothing of the world.
impl Kinded for std::convert::Infallible {
    fn kind(&self) -> &'static str {
        match *self {}
    }
}
