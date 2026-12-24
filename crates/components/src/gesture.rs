//! A press, as one machine for every part: from the stream of pointer events and keys to the stream of presses.

use std::marker::PhantomData;

use clocked::{Clock, Machine, Reset, Tick};
use scene::{Point, Scene};
use serde::Deserialize;
use ts_rs::TS;
use viewtree::Attr;

/// What marks a node a gesture drives, for the host's edge to find (`pointer.ts`) and for the laws to check.
pub const DRIVEN: Attr = Attr::Data("gesture");

/// The clock of the host's events: one tick for each event the edge parses.
pub struct Events;
impl Clock for Events {}

/// How far a pointer may move from where it went down and still be a press, in points.
pub const SLOP: f32 = 8.0;

/// The browser's id of a pointer: a finger, a pen or a mouse.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
pub struct PointerId(pub i32);

/// The keys that press a focused node.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
pub enum PressKey {
    Enter,
    Space,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
pub enum Held {
    Fresh,
    Repeating,
}

/// Everything the machine hears, parsed once by the host's edge. A point is in points from the window's top left.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, TS)]
#[serde(tag = "type")]
#[ts(rename = "PointerEvent")]
pub enum PointerEvent {
    Down {
        pointer: PointerId,
        x: f32,
        y: f32,
    },
    Move {
        pointer: PointerId,
        x: f32,
        y: f32,
    },
    Up {
        pointer: PointerId,
        x: f32,
        y: f32,
    },
    Cancel {
        pointer: PointerId,
    },
    /// The page under the pointer scrolled.
    Scroll,
    /// A key on the focused node, which the page knows and the machine does not.
    Key {
        key: PressKey,
        held: Held,
    },
}

/// A node was pressed: by a pointer, on [`Recogniser::target`] as it was before the event, or by a key, on the node with the
/// focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pressed;

#[derive(Debug, Clone, Copy, PartialEq)]
enum State {
    Idle,
    /// A pointer is down on a target and has not yet moved past the slop.
    Down {
        pointer: PointerId,
        origin: Point,
    },
    /// No pointer presses until this one, which went down first, has lifted or is cancelled.
    Cancelled {
        pointer: PointerId,
    },
}

/// The machine. `N` is what a region of the scene names, `C` what a layer of it is drawn from.
pub struct Recogniser<N, C> {
    state: State,
    scene: PhantomData<fn() -> (N, C)>,
}

impl<N, C> Default for Recogniser<N, C> {
    fn default() -> Self {
        Self {
            state: State::Idle,
            scene: PhantomData,
        }
    }
}

fn apart(a: Point, b: Point) -> f32 {
    (a.x - b.x).hypot(a.y - b.y)
}

/// A key presses a focused node whatever the pointer is doing; holding it down presses once.
fn key(held: Held) -> Option<Pressed> {
    (held == Held::Fresh).then_some(Pressed)
}

impl<N: Copy + PartialEq, C> Recogniser<N, C> {
    /// The node the pointer went down on, while it can still press it.
    #[must_use]
    pub fn target(&self, scene: &Scene<N, C>) -> Option<N> {
        match self.state {
            State::Down { origin, .. } => scene.hit(origin),
            State::Idle | State::Cancelled { .. } => None,
        }
    }

    fn idle(&mut self, scene: &Scene<N, C>, ev: PointerEvent) -> Option<Pressed> {
        match ev {
            PointerEvent::Key { held, .. } => key(held),
            PointerEvent::Down { pointer, x, y } => {
                let origin = Point { x, y };
                if scene.hit(origin).is_some() {
                    self.state = State::Down { pointer, origin };
                }
                None
            }
            PointerEvent::Move { .. }
            | PointerEvent::Up { .. }
            | PointerEvent::Cancel { .. }
            | PointerEvent::Scroll => None,
        }
    }

    fn down(
        &mut self,
        scene: &Scene<N, C>,
        ev: PointerEvent,
        (mine, origin): (PointerId, Point),
    ) -> Option<Pressed> {
        match ev {
            PointerEvent::Key { held, .. } => key(held),
            PointerEvent::Down { .. } | PointerEvent::Scroll => {
                self.state = State::Cancelled { pointer: mine };
                None
            }
            PointerEvent::Move { pointer, x, y } if pointer == mine => {
                let at = Point { x, y };
                if apart(origin, at) > SLOP || scene.hit(at) != scene.hit(origin) {
                    self.state = State::Cancelled { pointer: mine };
                }
                None
            }
            PointerEvent::Up { pointer, x, y } if pointer == mine => {
                self.state = State::Idle;
                let inside = scene.hit(Point { x, y });
                (inside.is_some() && inside == scene.hit(origin)).then_some(Pressed)
            }
            PointerEvent::Cancel { pointer } if pointer == mine => {
                self.state = State::Idle;
                None
            }
            // Another pointer's move, lift or cancel, which this machine never saw go down.
            PointerEvent::Move { .. } | PointerEvent::Up { .. } | PointerEvent::Cancel { .. } => {
                None
            }
        }
    }

    fn cancelled(&mut self, ev: PointerEvent, mine: PointerId) -> Option<Pressed> {
        match ev {
            PointerEvent::Key { held, .. } => key(held),
            PointerEvent::Up { pointer, .. } | PointerEvent::Cancel { pointer } => {
                if pointer == mine {
                    self.state = State::Idle;
                }
                None
            }
            PointerEvent::Down { .. } | PointerEvent::Move { .. } | PointerEvent::Scroll => None,
        }
    }
}

impl<N: Copy + PartialEq + 'static, C: 'static> Machine for Recogniser<N, C> {
    type Clock = Events;
    type In<'t> = (&'t Scene<N, C>, PointerEvent);
    type Out = Option<Pressed>;

    fn step(
        &mut self,
        _: Tick<Events>,
        (scene, ev): (&Scene<N, C>, PointerEvent),
    ) -> Option<Pressed> {
        match self.state {
            State::Idle => self.idle(scene, ev),
            State::Down { pointer, origin } => self.down(scene, ev, (pointer, origin)),
            State::Cancelled { pointer } => self.cancelled(ev, pointer),
        }
    }
}

impl<N, C> Reset for Recogniser<N, C> {
    fn reset(&mut self) {
        self.state = State::Idle;
    }
}
