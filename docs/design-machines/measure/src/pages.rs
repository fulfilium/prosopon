//! The looper's core and its painter written once in each candidate: wired by combinators, as a machine handed a
//! state its runner holds, and as plain structs whose fields are the parts. They share the parts of `looper`.

use crate::combinators::{Arrow, lift, mealy};
use crate::looper::{Heard, Meter, Mode, Played, Press, Ramp, Reading, Scene, Shown, Take, paint};
use crate::{Audio, Frame, Machine, Readout, Reset, Tick};

/// What the painter hears at a frame: the last reading, and a press if the pointer went down.
#[derive(Clone, Copy, Debug)]
pub struct Look {
    pub reading: Reading,
    pub pointer: Option<(f32, f32)>,
}

/// Candidate one: every wire a combinator.
pub mod wired {
    use super::{
        Arrow, Audio, Frame, Heard, Look, Meter, Mode, Played, Press, Ramp, Reading, Scene, Shown,
        Take,
    };
    use super::{lift, mealy, paint};

    #[must_use]
    pub fn looper() -> impl Arrow<Clock = Audio, In = Heard, Out = Played> {
        let take = mealy::<Audio, _, _, _, _>(Take::empty(), |t: &mut Take, (mic, press)| {
            (t.hear(mic, press), t.mode)
        });
        let gain = mealy::<Audio, _, _, _, _>(Ramp::UNITY, |r: &mut Ramp, (x, to)| r.apply(x, to));
        let meter =
            mealy::<Audio, _, _, _, _>(Meter::default(), |m: &mut Meter, x: f32| (x, m.level(x)));
        lift::<Audio, _, _, _>(|h: Heard| ((h.mic, h.press), h.gain))
            .then(take.beside(lift(|to: Option<f32>| to)))
            .then(lift(|((x, mode), to): ((f32, Mode), Option<f32>)| {
                ((x, to), mode)
            }))
            .then(gain.beside(lift(|mode: Mode| mode)))
            .then(meter.beside(lift(|mode: Mode| mode)))
            .then(lift(|((out, level), mode)| Played {
                out,
                reading: Reading { mode, level },
            }))
    }

    #[must_use]
    pub fn painter() -> impl Arrow<Clock = Frame, In = Look, Out = Option<Press>> {
        mealy::<Frame, _, _, _, _>(
            (Shown::default(), Scene::default()),
            |(shown, scene): &mut (Shown, Scene<Press>), look: Look| {
                paint(shown, look.reading, scene);
                look.pointer.and_then(|(x, y)| scene.hit(x, y))
            },
        )
    }
}

/// Candidate two: a machine is a description, and its runner holds the state it is handed.
pub mod held {
    use super::{
        Arrow, Audio, Frame, Heard, Look, Meter, Played, Press, Ramp, Reading, Scene, Shown, Take,
        paint,
    };

    pub struct Looper;

    pub struct Running {
        take: Take,
        gain: Ramp,
        meter: Meter,
    }

    impl Arrow for Looper {
        type Clock = Audio;
        type In = Heard;
        type Out = Played;
        type State = Running;

        fn start(&self) -> Running {
            Running {
                take: Take::empty(),
                gain: Ramp::UNITY,
                meter: Meter::default(),
            }
        }

        fn step(&self, s: &mut Running, heard: Heard) -> Played {
            let out = s
                .gain
                .apply(s.take.hear(heard.mic, heard.press), heard.gain);
            Played {
                out,
                reading: Reading {
                    mode: s.take.mode,
                    level: s.meter.level(out),
                },
            }
        }
    }

    pub struct Painter;

    #[derive(Default)]
    pub struct Painted {
        shown: Shown,
        pub scene: Scene<Press>,
    }

    impl Arrow for Painter {
        type Clock = Frame;
        type In = Look;
        type Out = Option<Press>;
        type State = Painted;

        fn start(&self) -> Painted {
            Painted::default()
        }

        fn step(&self, s: &mut Painted, look: Look) -> Option<Press> {
            paint(&mut s.shown, look.reading, &mut s.scene);
            look.pointer.and_then(|(x, y)| s.scene.hit(x, y))
        }
    }
}

/// Candidate three, the one the note chooses: plain structs whose fields are the parts, and a step that calls them.
/// Its looper sounds a sample a tick and shows its reading apart.
pub mod plain {
    use super::paint;
    use super::{
        Audio, Frame, Heard, Look, Machine, Meter, Press, Ramp, Reading, Readout, Reset, Scene,
        Shown, Take, Tick,
    };

    pub struct Looper {
        take: Take,
        gain: Ramp,
        meter: Meter,
    }

    impl Looper {
        #[must_use]
        pub fn new() -> Self {
            Self {
                take: Take::empty(),
                gain: Ramp::UNITY,
                meter: Meter::default(),
            }
        }
    }

    impl Default for Looper {
        fn default() -> Self {
            Self::new()
        }
    }

    /// A sample out at each tick; what the page shows is a reading, taken once a block.
    impl Machine for Looper {
        type Clock = Audio;
        type In = Heard;
        type Out = f32;

        fn step(&mut self, t: Tick<Audio>, heard: Heard) -> f32 {
            let out = self
                .gain
                .apply(self.take.hear(heard.mic, heard.press), heard.gain);
            self.meter.step(t, out)
        }
    }

    impl Reset for Looper {
        fn reset(&mut self) {
            self.take.reset();
            self.gain.reset();
            self.meter.reset();
        }
    }

    impl Readout for Looper {
        type Reading = Reading;
        fn reading(&self) -> Reading {
            Reading {
                mode: self.take.mode,
                level: self.meter.reading(),
            }
        }
    }

    #[derive(Default)]
    pub struct Painter {
        shown: Shown,
        pub scene: Scene<Press>,
    }

    impl Machine for Painter {
        type Clock = Frame;
        type In = Look;
        type Out = Option<Press>;

        fn step(&mut self, _: Tick<Frame>, look: Look) -> Option<Press> {
            paint(&mut self.shown, look.reading, &mut self.scene);
            look.pointer.and_then(|(x, y)| self.scene.hit(x, y))
        }
    }
}

/// A session at the looper, the same on every run: a tone, with a press every tenth of a second.
#[must_use]
pub fn session(len: usize) -> Vec<Heard> {
    let script = [
        Press::Record,
        Press::Play,
        Press::Overdub,
        Press::Play,
        Press::Stop,
        Press::Play,
    ];
    crate::chain::tone(len)
        .into_iter()
        .enumerate()
        .map(|(n, mic)| Heard {
            mic,
            press: (n % 4_800 == 0).then(|| script[n / 4_800 % script.len()]),
            gain: (n % 7_000 == 0).then_some(if n % 14_000 == 0 { 0.5 } else { 1.0 }),
        })
        .collect()
}
