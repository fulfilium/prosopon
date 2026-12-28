//! One ordered stack of layers that owns focus and keys.

use std::collections::BTreeMap;

use clocked::{Full, Keyed, Machine, Part, Readout, Reset, Tick, Wiring};
use scene::Scene;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// What a layer is known by. An application names its layers once, as constants.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LayerId(pub &'static str);

/// Where focus was before a layer opened, and goes back to when it goes: the page itself, or the field marked
/// `data-field` with this name (`Effect::Focus`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", content = "name")]
pub enum Opener {
    Page,
    Field(String),
}

/// How a layer stands in the stack. A focused layer takes the focus and Escape from what is below it, so it knows what to
/// give the focus back to. How much of the page it covers is not said here: it follows from where it stands
/// (`sheet::Edge`), and the focus may go on to what it leaves free. A floating layer, such as a toast, takes neither.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Layer {
    Focused(Opener),
    Floating,
}

/// The keys a layer hears, which the host's edge parses once. Each is kept from the browser's own use of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
pub enum Key {
    Escape,
    Tab,
    ShiftTab,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// A layer on top of those of its own standing. One already in the stack stays where it is.
    Push(LayerId, Layer),
    /// The head goes. Nothing happens when no layer is focused.
    Pop,
    Remove(LayerId),
    /// For the head alone.
    Key(Key),
}

/// What a step tells the page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Told<O> {
    Nothing,
    /// Focus goes back to where the layer that went had it from.
    Focus(Opener),
    /// The head's own answer to a key.
    Layer(LayerId, O),
    /// The stack holds as many layers as it can.
    Full(Full<LayerId>),
}

/// Who the stack gives the focus to: the head, or the page when no layer is focused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    Page,
    On(LayerId),
}

/// The layers of a page, each a part `M` kept by its id. Floating layers are always above focused ones, so a toast
/// sits above a sheet whichever opened first. The head is the topmost focused layer.
pub struct Layers<M: Part, S: ?Sized, const N: usize> {
    parts: Keyed<LayerId, M, S, N>,
    /// Top first.
    floating: Vec<LayerId>,
    /// Top first, each with where its focus goes back to.
    focused: Vec<(LayerId, Opener)>,
}

impl<M: Part, S: ?Sized, const N: usize> Layers<M, S, N> {
    /// No layers, and `N` parts from `make`, at rest.
    pub fn new(
        make: impl FnMut() -> M,
        lend: for<'t> fn(&'t S, &LayerId) -> Option<M::Lent<'t>>,
    ) -> Self {
        Self {
            parts: Keyed::new(make, lend),
            floating: Vec::new(),
            focused: Vec::new(),
        }
    }

    /// The layers from the top.
    #[must_use]
    pub fn order(&self) -> Vec<LayerId> {
        self.floating
            .iter()
            .copied()
            .chain(self.focused.iter().map(|&(id, _)| id))
            .collect()
    }

    /// The floating layers from the top, which are the first of `order`.
    #[must_use]
    pub fn floating(&self) -> &[LayerId] {
        &self.floating
    }

    #[must_use]
    pub fn head(&self) -> Option<LayerId> {
        self.focused.first().map(|&(id, _)| id)
    }

    #[must_use]
    pub fn focus(&self) -> Focus {
        self.head().map_or(Focus::Page, Focus::On)
    }

    fn insert(&mut self, id: LayerId, layer: Layer) -> Result<(), Full<LayerId>> {
        let mut ids = self.order();
        ids.push(id);
        self.parts.reconcile(ids)?;
        match layer {
            Layer::Focused(opener) => self.focused.insert(0, (id, opener)),
            Layer::Floating => self.floating.insert(0, id),
        }
        Ok(())
    }

    /// Takes `id` out, and answers the focus it owes when it was the head.
    fn remove(&mut self, id: LayerId) -> Option<Opener> {
        self.floating.retain(|&f| f != id);
        let owed = (self.head() == Some(id)).then(|| self.focused.remove(0).1);
        self.focused.retain(|&(m, _)| m != id);
        self.parts.retain(|&k| k != id);
        owed
    }
}

impl<M: Part, S: ?Sized + 'static, const N: usize> Layers<M, S, N>
where
    M::Reading: Clone,
{
    /// What each layer's part reads.
    #[must_use]
    pub fn parts(&self) -> BTreeMap<LayerId, M::Reading> {
        self.parts.reading()
    }

    /// The scene of the layers drawn together, in `into`: items from the bottom layer up, so the top is drawn last.
    /// A layer below the head claims no region, since the head holds it inert. The regions of a floating layer come
    /// before the head's, so where one lies over a target of the head's, `Scene::hit` answers the head's.
    pub fn compose<'a, N2: Copy + 'a, C: Clone + 'a>(
        &self,
        into: &mut Scene<N2, C>,
        scene_of: impl Fn(LayerId) -> Option<&'a Scene<N2, C>>,
    ) {
        into.clear();
        let bottom_up = self
            .focused
            .iter()
            .rev()
            .map(|&(id, _)| id)
            .chain(self.floating.iter().rev().copied());
        for scene in bottom_up.filter_map(&scene_of) {
            into.items.extend_from_slice(&scene.items);
        }
        let floating = self.floating.iter().rev().copied();
        for scene in floating.chain(self.head()).filter_map(scene_of) {
            into.regions.extend_from_slice(&scene.regions);
        }
    }
}

impl<M: Part, S: ?Sized + 'static, const N: usize> Machine for Layers<M, S, N>
where
    M::Ev: From<Key>,
{
    type Clock = M::Clock;
    type In<'t> = (&'t S, Event);
    type Out = Told<M::Out>;

    fn step(&mut self, tick: Tick<M::Clock>, (store, event): (&S, Event)) -> Told<M::Out> {
        match event {
            Event::Push(id, layer) => {
                if self.order().contains(&id) {
                    return Told::Nothing;
                }
                self.insert(id, layer)
                    .map_or_else(Told::Full, |()| Told::Nothing)
            }
            Event::Pop => self
                .head()
                .and_then(|head| self.remove(head))
                .map_or(Told::Nothing, Told::Focus),
            Event::Remove(id) => self.remove(id).map_or(Told::Nothing, Told::Focus),
            Event::Key(key) => self.head().map_or(Told::Nothing, |head| {
                // The head is held, and a store with no entry for it answers `Gone`: it hears nothing.
                self.parts
                    .step(tick, (store, (head, key.into())))
                    .map_or(Told::Nothing, |(id, out)| Told::Layer(id, out))
            }),
        }
    }

    fn wiring(&self) -> Wiring {
        Wiring::routed::<Self>([("parts".into(), self.parts.wiring())])
    }
}

/// Empty, and focus on the page.
impl<M: Part, S: ?Sized, const N: usize> Reset for Layers<M, S, N> {
    fn reset(&mut self) {
        self.parts.reset();
        self.floating.clear();
        self.focused.clear();
    }
}
