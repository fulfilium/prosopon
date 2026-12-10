//! Typeset layers, memoised by content. Typesetting is a pure function from content to a layer, too slow for a frame
//! (a first Typst compile takes milliseconds), so it runs on a clock of its own: the frame asks for content it has no
//! layer for through a queue, and the layer comes back through another. The frame keeps the layers in a [`Memo`] of
//! fixed size, keyed by the content's hash. Content that changes is a new key and an unchanged one a hit, so nothing
//! is marked dirty. While a place's new layer is on its way, the place draws the layer it drew last.

use std::hash::{DefaultHasher, Hash, Hasher};

use clocked::{Clock, Full, Machine, Queue, Read, Tick, Write, queue};

use crate::{Item, Place, Scene};

/// What makes a layer from content: Typst in a host, a stand-in in a test. Its meaning is a pure function of the
/// content, so a memo may answer for it; `&mut self` lets it keep caches of its own, which change no answer.
pub trait Typeset {
    type Content: Copy + Hash + Send;
    type Layer: Send;
    fn typeset(&mut self, content: Self::Content) -> Self::Layer;
}

/// The hash of a layer's content: all the memo knows a layer by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Key(u64);

impl Key {
    fn of(content: impl Hash) -> Self {
        let mut hasher = DefaultHasher::new();
        content.hash(&mut hasher);
        Self(hasher.finish())
    }
}

/// The typesetter, on its own clock `A`: each tick it typesets the oldest content asked for and sends the layer back.
/// When the way back is full it holds the layer and sends it at a later tick, before it takes the next content.
pub struct Typesetter<A, T: Typeset, const N: usize> {
    typeset: T,
    asked: Read<A, Queue<T::Content, N>>,
    typeset_out: Write<A, Queue<(Key, T::Layer), N>>,
    hand: Hand<T::Layer>,
}

/// What the typesetter holds between ticks.
enum Hand<L> {
    Empty,
    Holding(Key, L),
}

impl<A: Clock, T: Typeset, const N: usize> Machine for Typesetter<A, T, N> {
    type Clock = A;
    type In<'t> = ();
    type Out = ();
    fn step(&mut self, t: Tick<A>, (): ()) {
        let next = match std::mem::replace(&mut self.hand, Hand::Empty) {
            Hand::Holding(key, layer) => Some((key, layer)),
            Hand::Empty => self
                .asked
                .pop(t)
                .map(|content| (Key::of(content), self.typeset.typeset(content))),
        };
        if let Some(made) = next
            && let Err(Full((key, layer))) = self.typeset_out.push(t, made)
        {
            self.hand = Hand::Holding(key, layer);
        }
    }
}

/// One of the memo's places for a layer.
enum Slot<L> {
    Free,
    /// Asked of the typesetter and not yet back; never taken for other content.
    Asked(Key),
    /// `drawn` is the last frame that drew it, counted from 1.
    Ready {
        key: Key,
        layer: L,
        drawn: u64,
    },
}

/// The frame's layers, on clock `B`: `S` slots and the key each of `P` places drew last, with the two ends of the
/// typesetter's queues, each of `N`. A layer is evicted when its slot is needed and the frame being drawn does not
/// draw it; of those, the one drawn longest ago goes first. Content waits to be asked for while every slot is drawn
/// or asked, so `S` should be at least twice the layers a frame draws: one for each place's last layer, one for its
/// next.
pub struct Memo<B, T: Typeset, const N: usize, const S: usize, const P: usize> {
    ask: Write<B, Queue<T::Content, N>>,
    typeset_in: Read<B, Queue<(Key, T::Layer), N>>,
    slots: [Slot<T::Layer>; S],
    places: [Option<Key>; P],
    frame: u64,
}

/// A typesetter on clock `A` and the memo on clock `B` it answers.
pub fn typesetting<A, B, T, const N: usize, const S: usize, const P: usize>(
    typeset: T,
) -> (Typesetter<A, T, N>, Memo<B, T, N, S, P>)
where
    T: Typeset,
{
    let (ask, asked) = queue();
    let (typeset_out, typeset_in) = queue();
    (
        Typesetter {
            typeset,
            asked,
            typeset_out,
            hand: Hand::Empty,
        },
        Memo {
            ask,
            typeset_in,
            slots: std::array::from_fn(|_| Slot::Free),
            places: [None; P],
            frame: 0,
        },
    )
}

impl<B: Clock, T: Typeset, const N: usize, const S: usize, const P: usize> Memo<B, T, N, S, P> {
    /// The frame at `t` draws `scene`: the layers typeset since the last frame are kept, each place draws the layer
    /// of its content when it is ready and its last layer when not, and content with no layer is asked for. Nothing
    /// is allocated; an evicted layer is dropped.
    pub fn frame<R>(&mut self, t: Tick<B>, scene: &Scene<R, T::Content>) {
        while let Some((key, layer)) = self.typeset_in.pop(t) {
            if let Some(slot) = self.slot(key) {
                *slot = Slot::Ready {
                    key,
                    layer,
                    drawn: 0,
                };
            }
        }
        self.frame += 1;
        let frame = self.frame;
        for (place, key) in layers(scene) {
            let shown = if self.ready(key) {
                Some(key)
            } else {
                self.places[place.0]
            };
            self.places[place.0] = shown;
            if let Some(Slot::Ready { drawn, .. }) = shown.and_then(|key| self.slot(key)) {
                *drawn = frame;
            }
        }
        for item in &scene.items {
            if let Item::Layer { content, .. } = *item {
                self.ask(t, content);
            }
        }
    }

    /// The layer `place` draws this frame, if it has drawn one.
    #[must_use]
    pub fn shown(&self, place: Place) -> Option<&T::Layer> {
        let key = self.places[place.0]?;
        self.slots.iter().find_map(|slot| match slot {
            Slot::Ready { key: k, layer, .. } if *k == key => Some(layer),
            Slot::Free | Slot::Asked(_) | Slot::Ready { .. } => None,
        })
    }

    fn ready(&self, key: Key) -> bool {
        self.slots
            .iter()
            .any(|slot| matches!(slot, Slot::Ready { key: k, .. } if *k == key))
    }

    /// The slot that holds or awaits `key`.
    fn slot(&mut self, key: Key) -> Option<&mut Slot<T::Layer>> {
        self.slots.iter_mut().find(|slot| match slot {
            Slot::Asked(k) | Slot::Ready { key: k, .. } => *k == key,
            Slot::Free => false,
        })
    }

    /// Asks for `content` unless a slot holds or awaits it, taking a slot for it if one is free or evictable and the
    /// queue has room; otherwise the next frame asks again.
    fn ask(&mut self, t: Tick<B>, content: T::Content) {
        let key = Key::of(content);
        if self.slot(key).is_some() {
            return;
        }
        let frame = self.frame;
        let evictable = self
            .slots
            .iter_mut()
            .filter_map(|slot| match slot {
                Slot::Free => Some((0, slot)),
                Slot::Ready { drawn, .. } if *drawn < frame => Some((*drawn + 1, slot)),
                Slot::Asked(_) | Slot::Ready { .. } => None,
            })
            .min_by_key(|(age, _)| *age);
        if let Some((_, slot)) = evictable
            && self.ask.push(t, content).is_ok()
        {
            *slot = Slot::Asked(key);
        }
    }
}

/// Each layer of `scene`, as its place and its content's key.
fn layers<R, C: Hash + Copy>(scene: &Scene<R, C>) -> impl Iterator<Item = (Place, Key)> + '_ {
    scene.items.iter().filter_map(|item| match *item {
        Item::Layer { place, content, .. } => Some((place, Key::of(content))),
        Item::Fill { .. } => None,
    })
}
