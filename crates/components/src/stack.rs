//! The stack of focused layers a page keeps, as one circuit the browser host drives (`web/src/prosopon/layers.ts`).

use std::marker::PhantomData;

use clocked::{Circuit, Events, Readout, Tick, Wiring};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use ts_rs::TS;

use crate::layers::{Event, Key, Layer, LayerId, Layers, Opener, Told};
use crate::sheet::{Ev, Seat};

/// The names of an application's layers.
///
/// The browser spells each the same way. A name the application does not
/// list is refused when the browser's message is parsed, so a layer that is not one of these cannot be pushed.
pub trait Named: Copy + Serialize + DeserializeOwned + 'static {
    /// Every layer, so a name that comes back from the stack is looked up and not parsed again.
    const ALL: &'static [Self];

    fn id(self) -> LayerId;
}

/// What the browser tells the stack.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
#[serde(tag = "type")]
#[ts(rename = "StackEvent")]
pub enum Heard<L> {
    /// A layer came up, over the focus `opener` had. One already up stays where it is.
    Opened { layer: L, opener: Opener },
    /// A layer went, by whatever way: the head's focus goes back, and another layer's goes nowhere.
    Closed { layer: L },
    /// A key the head hears.
    Key { key: Key },
    /// A tap on the scrim: the head is asked what Escape asks it.
    Scrim,
}

/// What the browser does next.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "type")]
#[ts(rename = "StackTold")]
pub enum Next<L> {
    Nothing,
    /// The layer is asked to shut itself.
    Dismiss {
        layer: L,
    },
    /// A layer that was the head has gone: focus goes back to its opener.
    Focus {
        opener: Opener,
    },
}

/// What the browser draws: the layers from the head down.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(rename = "StackReading")]
pub struct Reading<L> {
    pub layers: Vec<L>,
}

/// The focused layers of a page, at most `N`.
///
/// They are kept in the order they stand, with which of them has the keys and where focus goes back to.
pub struct Stack<L: Named, const N: usize> {
    layers: Layers<Seat, (), N>,
    names: PhantomData<L>,
}

impl<L: Named, const N: usize> Default for Stack<L, N> {
    fn default() -> Self {
        Self {
            layers: Layers::new(Seat::default, |(), _| Some(())),
            names: PhantomData,
        }
    }
}

impl<L: Named, const N: usize> Stack<L, N> {
    fn tell(&mut self, tick: Tick<Events>, event: Event) -> Next<L> {
        match self.layers.step(tick, (&(), event)) {
            Told::Layer(id, Some(Ev::Dismiss)) => {
                Self::named(id).map_or(Next::Nothing, |layer| Next::Dismiss { layer })
            }
            Told::Focus(opener) => Next::Focus { opener },
            Told::Nothing | Told::Layer(..) | Told::Full(_) => Next::Nothing,
        }
    }

    fn named(id: LayerId) -> Option<L> {
        L::ALL.iter().copied().find(|l| l.id() == id)
    }
}

impl<L: Named, const N: usize> Circuit for Stack<L, N> {
    type Clock = Events;
    type In<'t> = Heard<L>;
    type Out = Next<L>;

    fn step(&mut self, tick: Tick<Events>, heard: Heard<L>) -> Next<L> {
        match heard {
            Heard::Opened { layer, opener } => {
                self.tell(tick, Event::Push(layer.id(), Layer::Focused(opener)))
            }
            Heard::Closed { layer } => self.tell(tick, Event::Remove(layer.id())),
            Heard::Key { key } => self.tell(tick, Event::Key(key)),
            Heard::Scrim => self.tell(tick, Event::Key(Key::Escape)),
        }
    }

    fn wiring(&self) -> Wiring {
        Wiring::routed::<Self>([("layers".into(), self.layers.wiring())])
    }
}

impl<L: Named, const N: usize> Readout for Stack<L, N> {
    type Reading = Reading<L>;

    fn reading(&self) -> Reading<L> {
        Reading {
            layers: self
                .layers
                .order()
                .into_iter()
                .filter_map(Self::named)
                .collect(),
        }
    }
}
