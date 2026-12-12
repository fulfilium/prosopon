//! A press, as one machine for every part: from the stream of pointer events and keys to the stream of gestures.

use std::marker::PhantomData;
use std::time::Duration;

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

/// Everything the machine hears, parsed once by the host's edge. A point is in points from the page's top left and `ms`
/// is the browser's timestamp of the event.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, TS)]
#[serde(tag = "type")]
#[ts(rename = "PointerEvent")]
pub enum PointerEvent {
    Down {
        pointer: PointerId,
        x: f32,
        y: f32,
        #[ts(type = "number")]
        ms: u64,
    },
    Move {
        pointer: PointerId,
        x: f32,
        y: f32,
        #[ts(type = "number")]
        ms: u64,
    },
    Up {
        pointer: PointerId,
        x: f32,
        y: f32,
        #[ts(type = "number")]
        ms: u64,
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

/// Points a second.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Velocity {
    pub x: f32,
    pub y: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Gesture {
    Press,
    Drag { from: Point, to: Point },
    Release { velocity: Velocity },
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Sample {
    at: Point,
    ms: u64,
}

impl Sample {
    /// How fast the pointer went from `self` to `to`; none if no time passed.
    fn velocity_to(self, to: Sample) -> Velocity {
        let seconds = Duration::from_millis(to.ms.saturating_sub(self.ms)).as_secs_f32();
        if seconds > 0.0 {
            Velocity {
                x: (to.at.x - self.at.x) / seconds,
                y: (to.at.y - self.at.y) / seconds,
            }
        } else {
            Velocity { x: 0.0, y: 0.0 }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum State {
    Idle,
    /// A pointer is down on a target and has not yet moved past the slop.
    Down {
        pointer: PointerId,
        at: Sample,
        origin: Point,
    },
    Dragging {
        pointer: PointerId,
        origin: Point,
        at: Sample,
        velocity: Velocity,
    },
    /// Nothing is a press until a pointer lifts.
    Cancelled,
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
fn key(held: Held) -> Option<Gesture> {
    (held == Held::Fresh).then_some(Gesture::Press)
}

fn sample(x: f32, y: f32, ms: u64) -> Sample {
    Sample {
        at: Point { x, y },
        ms,
    }
}

impl<N: Copy + PartialEq, C> Recogniser<N, C> {
    /// The node the pointer went down on, while it is down.
    #[must_use]
    pub fn target(&self, scene: &Scene<N, C>) -> Option<N> {
        match self.state {
            State::Down { origin, .. } | State::Dragging { origin, .. } => scene.hit(origin),
            State::Idle | State::Cancelled => None,
        }
    }

    fn idle(&mut self, scene: &Scene<N, C>, ev: PointerEvent) -> Option<Gesture> {
        match ev {
            PointerEvent::Key { held, .. } => key(held),
            PointerEvent::Down { pointer, x, y, ms } => {
                let at = sample(x, y, ms);
                if scene.hit(at.at).is_some() {
                    self.state = State::Down {
                        pointer,
                        at,
                        origin: at.at,
                    };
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
        (mine, last, origin): (PointerId, Sample, Point),
    ) -> Option<Gesture> {
        match ev {
            PointerEvent::Key { held, .. } => key(held),
            PointerEvent::Down { .. } | PointerEvent::Scroll => {
                self.state = State::Cancelled;
                None
            }
            PointerEvent::Move { pointer, x, y, ms } if pointer == mine => {
                let at = sample(x, y, ms);
                if apart(origin, at.at) > SLOP {
                    self.state = State::Dragging {
                        pointer,
                        origin,
                        at,
                        velocity: last.velocity_to(at),
                    };
                    Some(Gesture::Drag {
                        from: origin,
                        to: at.at,
                    })
                } else if scene.hit(at.at) == scene.hit(origin) {
                    self.state = State::Down {
                        pointer,
                        at,
                        origin,
                    };
                    None
                } else {
                    self.state = State::Cancelled;
                    None
                }
            }
            PointerEvent::Up { pointer, x, y, .. } if pointer == mine => {
                self.state = State::Idle;
                let inside = scene.hit(Point { x, y });
                (inside.is_some() && inside == scene.hit(origin)).then_some(Gesture::Press)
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

    fn dragging(
        &mut self,
        ev: PointerEvent,
        (mine, origin, last, velocity): (PointerId, Point, Sample, Velocity),
    ) -> Option<Gesture> {
        match ev {
            PointerEvent::Key { held, .. } => key(held),
            PointerEvent::Down { .. } => {
                self.state = State::Cancelled;
                None
            }
            PointerEvent::Move { pointer, x, y, ms } if pointer == mine => {
                let at = sample(x, y, ms);
                self.state = State::Dragging {
                    pointer,
                    origin,
                    at,
                    velocity: last.velocity_to(at),
                };
                Some(Gesture::Drag {
                    from: origin,
                    to: at.at,
                })
            }
            PointerEvent::Up { pointer, .. } if pointer == mine => {
                self.state = State::Idle;
                Some(Gesture::Release { velocity })
            }
            PointerEvent::Cancel { pointer } if pointer == mine => {
                self.state = State::Idle;
                None
            }
            PointerEvent::Move { .. }
            | PointerEvent::Up { .. }
            | PointerEvent::Cancel { .. }
            | PointerEvent::Scroll => None,
        }
    }

    fn cancelled(&mut self, ev: PointerEvent) -> Option<Gesture> {
        match ev {
            PointerEvent::Key { held, .. } => key(held),
            PointerEvent::Up { .. } | PointerEvent::Cancel { .. } => {
                self.state = State::Idle;
                None
            }
            PointerEvent::Down { .. } | PointerEvent::Move { .. } | PointerEvent::Scroll => None,
        }
    }
}

impl<N: Copy + PartialEq + 'static, C: 'static> Machine for Recogniser<N, C> {
    type Clock = Events;
    type In<'t> = (&'t Scene<N, C>, PointerEvent);
    type Out = Option<Gesture>;

    fn step(
        &mut self,
        _: Tick<Events>,
        (scene, ev): (&Scene<N, C>, PointerEvent),
    ) -> Option<Gesture> {
        match self.state {
            State::Idle => self.idle(scene, ev),
            State::Down {
                pointer,
                at,
                origin,
            } => self.down(scene, ev, (pointer, at, origin)),
            State::Dragging {
                pointer,
                origin,
                at,
                velocity,
            } => self.dragging(ev, (pointer, origin, at, velocity)),
            State::Cancelled => self.cancelled(ev),
        }
    }
}

impl<N, C> Reset for Recogniser<N, C> {
    fn reset(&mut self) {
        self.state = State::Idle;
    }
}
