//! What is true: a cart on a rail and a pole on the cart, under the push of the motor and of a finger.

use std::f64::consts::FRAC_PI_2;

use clocked::{Clock, Periodic};

/// The clock of what is true. A schedule is in its ticks.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Truth;
impl Clock for Truth {}
impl Periodic for Truth {
    const RATE: u32 = 1000;
}

/// Metres, kilograms, seconds and newtons.
pub const CART: f64 = 0.6;
pub const POLE: f64 = 0.2;
pub const HALF: f64 = 0.5;
pub const GRAVITY: f64 = 9.81;
/// The cart's middle stays this near to the middle of the rail.
pub const RAIL: f64 = 1.2;
pub const LENGTH: f64 = 2.0 * HALF;
/// How fast the brake takes the cart's speed away.
const BRAKING: f64 = 12.0;
/// The turn of a uniform rod on a pivot: `3 / 4l`.
pub const TURN: f64 = 3.0 / (4.0 * HALF);

/// How far the tip of the finger reaches, and how hard it pushes for each metre that the pole is inside it. It pushes no
/// harder when the pole is further in than that.
pub const FINGER: f64 = 0.1;
const FIRM: f64 = 20.0;

/// `place` is from the middle of the rail to the right.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cart {
    pub place: f64,
    pub speed: f64,
}

/// `lean` is the angle from upright to the right, `spin` its speed.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pole {
    pub lean: f64,
    pub spin: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Body {
    pub cart: Cart,
    pub pole: Pole,
}

/// What the motor was last told.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Motor {
    /// Push the cart to the right with so many newtons.
    Push(f64),
    Brake,
}

impl Motor {
    /// What it does so many seconds after it was told. A push that nobody renews ends in the brake.
    #[must_use]
    pub fn after(self, seconds: f64) -> Self {
        if seconds < 0.02 { self } else { Self::Brake }
    }
}

/// The side to which a finger pushes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Side {
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Finger {
    Away,
    /// Its tip, from the middle of the rail to the right and from the cart up. It keeps its side until it is lifted: a
    /// quick finger is past the pole before the pole gives way, and goes on pushing it, however far ahead it is.
    At {
        across: f64,
        up: f64,
        pushes: Side,
    },
}

/// What a finger does to the pole: a push to the right, across the pole, so far along it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Touch {
    push: f64,
    along: f64,
}

impl Touch {
    pub const NONE: Self = Self {
        push: 0.0,
        along: 0.0,
    };
}

/// How far along the pole the point lies, and how far to the right of the point the pole lies.
fn from_pole(body: &Body, across: f64, up: f64) -> (f64, f64) {
    let (sin, cos) = body.pole.lean.sin_cos();
    let from_pivot = across - body.cart.place;
    (from_pivot * sin + up * cos, up * sin - from_pivot * cos)
}

impl Finger {
    /// A finger that comes down here. It pushes to the side on which the pole lies of it.
    #[must_use]
    pub fn press(body: &Body, across: f64, up: f64) -> Self {
        let (_, beside) = from_pole(body, across, up);
        let pushes = if beside < 0.0 {
            Side::Left
        } else {
            Side::Right
        };
        Self::At { across, up, pushes }
    }

    /// The same finger with its tip here. One that is away stays away.
    #[must_use]
    pub const fn slide(self, across: f64, up: f64) -> Self {
        match self {
            Self::Away => Self::Away,
            Self::At { pushes, .. } => Self::At { across, up, pushes },
        }
    }

    /// The same finger on another body, as if it came down now.
    #[must_use]
    pub fn again(self, body: &Body) -> Self {
        match self {
            Self::Away => Self::Away,
            Self::At { across, up, .. } => Self::press(body, across, up),
        }
    }

    /// A pole that lies is not lifted.
    #[must_use]
    pub fn on(self, body: &Body) -> Touch {
        match self {
            Self::At { .. } if body.lies() => Touch::NONE,
            Self::Away => Touch::NONE,
            Self::At { across, up, pushes } => {
                let (along, beside) = from_pole(body, across, up);
                let side = match pushes {
                    Side::Left => -1.0,
                    Side::Right => 1.0,
                };
                let inside = (FINGER - side * beside).min(FINGER);
                if (0.0..=LENGTH).contains(&along) && inside > 0.0 {
                    Touch {
                        push: side * FIRM * inside,
                        along,
                    }
                } else {
                    Touch::NONE
                }
            }
        }
    }
}

impl Body {
    /// The pole lies on the rail.
    #[must_use]
    pub fn lies(&self) -> bool {
        self.pole.lean.abs() >= FRAC_PI_2
    }

    /// The same body `dt` seconds later. The world takes a step of a millisecond, and so does what the toy believes, which
    /// knows the motor and not the finger.
    #[must_use]
    pub fn after(self, motor: Motor, touch: Touch, dt: f64) -> Self {
        let Self { cart, pole } = self;
        let (sin, cos) = pole.lean.sin_cos();
        let rod = POLE * HALF;
        // How fast the spin grows when the cart does not.
        let free = TURN * (GRAVITY * sin + touch.push * touch.along / rod);
        let speed = match motor {
            Motor::Push(newtons) => {
                let push = newtons + touch.push * cos + rod * pole.spin * pole.spin * sin;
                cart.speed + dt * (push - rod * free * cos) / (CART + POLE - rod * TURN * cos * cos)
            }
            Motor::Brake => cart.speed - cart.speed.clamp(-BRAKING * dt, BRAKING * dt),
        };
        let ahead = cart.place + speed * dt;
        let place = ahead.clamp(-RAIL, RAIL);
        let speed = if (-RAIL..=RAIL).contains(&ahead) {
            speed
        } else {
            0.0
        };
        let pole = Pole {
            spin: pole.spin + free * dt - TURN * cos * (speed - cart.speed),
            ..pole
        };
        let lean = pole.lean + pole.spin * dt;
        Self {
            cart: Cart { place, speed },
            pole: if lean.abs() < FRAC_PI_2 {
                Pole { lean, ..pole }
            } else {
                Pole {
                    lean: FRAC_PI_2.copysign(lean),
                    spin: 0.0,
                }
            },
        }
    }
}

/// All that is true at one moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct World {
    pub body: Body,
    pub finger: Finger,
    told: Motor,
    /// Milliseconds since the motor was told.
    since: u32,
}

impl World {
    #[must_use]
    pub const fn new(body: Body) -> Self {
        Self {
            body,
            finger: Finger::Away,
            told: Motor::Brake,
            since: 0,
        }
    }

    pub fn tell(&mut self, motor: Motor) {
        self.told = motor;
        self.since = 0;
    }

    /// What the motor was last told.
    #[must_use]
    pub const fn told(&self) -> Motor {
        self.told
    }

    /// What the motor does now.
    fn motor(&self) -> Motor {
        self.told.after(f64::from(self.since) / 1000.0)
    }

    /// The world one millisecond later.
    #[must_use]
    pub fn after(self) -> Self {
        Self {
            body: self
                .body
                .after(self.motor(), self.finger.on(&self.body), 0.001),
            since: self.since.saturating_add(1),
            ..self
        }
    }
}
