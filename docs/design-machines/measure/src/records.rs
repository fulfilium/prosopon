//! A structure of machines as a machine of structures: a record of three named loops becomes one machine whose
//! input, output and state are records of the same shape, written by `product!`, by hand, and as an array. Each
//! form then drives a band (the loops mixed, a gain, a meter); a test checks the forms are one band.

use crate::looper::{Meter, Press, Ramp, Take};
use crate::{Audio, Machine, Tick};

/// What reaches the band at one tick: the microphone, a press for any of the loops, and a gain.
#[derive(Clone, Copy, Debug)]
pub struct Cue {
    pub mic: f32,
    pub kick: Option<Press>,
    pub bass: Option<Press>,
    pub voice: Option<Press>,
    pub gain: Option<f32>,
}

/// The supported form: `product!` writes the records and the step.
pub mod derived {
    use super::{Audio, Cue, Machine, Meter, Ramp, Take, Tick};
    use crate::Reset;

    crate::product! {
        pub struct Loops, LoopsIn, LoopsOut on Audio { kick: Take, bass: Take, voice: Take }
    }

    pub struct Band {
        pub loops: Loops,
        pub gain: Ramp,
        pub meter: Meter,
    }

    impl Machine for Band {
        type Clock = Audio;
        type In = Cue;
        type Out = f32;
        fn step(&mut self, t: Tick<Audio>, cue: Cue) -> f32 {
            let LoopsOut { kick, bass, voice } = self.loops.step(
                t,
                LoopsIn {
                    kick: (cue.mic, cue.kick),
                    bass: (cue.mic, cue.bass),
                    voice: (cue.mic, cue.voice),
                },
            );
            let out = self.gain.step(t, (kick + bass + voice, cue.gain));
            self.meter.step(t, out)
        }
    }

    /// The band routes, so its reset is written by hand; the loops' is the product's.
    impl Reset for Band {
        fn reset(&mut self) {
            self.loops.reset();
            self.gain.reset();
            self.meter.reset();
        }
    }
}

/// A plain struct, its step written by hand.
pub mod plain {
    use super::{Audio, Cue, Machine, Meter, Ramp, Take, Tick};

    pub struct Band {
        pub kick: Take,
        pub bass: Take,
        pub voice: Take,
        pub gain: Ramp,
        pub meter: Meter,
    }

    impl Machine for Band {
        type Clock = Audio;
        type In = Cue;
        type Out = f32;
        fn step(&mut self, t: Tick<Audio>, cue: Cue) -> f32 {
            let kick = self.kick.step(t, (cue.mic, cue.kick));
            let bass = self.bass.step(t, (cue.mic, cue.bass));
            let voice = self.voice.step(t, (cue.mic, cue.voice));
            let out = self.gain.step(t, (kick + bass + voice, cue.gain));
            self.meter.step(t, out)
        }
    }
}

/// The plain struct with the loops in an array, a machine of arrays by the product instance: the loops lose their
/// names and gain an index.
pub mod array {
    use super::{Audio, Cue, Machine, Meter, Ramp, Take, Tick};

    pub struct Band {
        pub loops: [Take; 3],
        pub gain: Ramp,
        pub meter: Meter,
    }

    impl Machine for Band {
        type Clock = Audio;
        type In = Cue;
        type Out = f32;
        fn step(&mut self, t: Tick<Audio>, cue: Cue) -> f32 {
            let [kick, bass, voice] = self.loops.step(
                t,
                [
                    (cue.mic, cue.kick),
                    (cue.mic, cue.bass),
                    (cue.mic, cue.voice),
                ],
            );
            let out = self.gain.step(t, (kick + bass + voice, cue.gain));
            self.meter.step(t, out)
        }
    }
}

/// Each form's band at rest.
#[must_use]
pub fn bands() -> (derived::Band, plain::Band, array::Band) {
    (
        derived::Band {
            loops: derived::Loops {
                kick: Take::empty(),
                bass: Take::empty(),
                voice: Take::empty(),
            },
            gain: Ramp::UNITY,
            meter: Meter::default(),
        },
        plain::Band {
            kick: Take::empty(),
            bass: Take::empty(),
            voice: Take::empty(),
            gain: Ramp::UNITY,
            meter: Meter::default(),
        },
        array::Band {
            loops: [Take::empty(), Take::empty(), Take::empty()],
            gain: Ramp::UNITY,
            meter: Meter::default(),
        },
    )
}

/// A session at the band, the same on every run: the looper's session, with the loops pressed in turn.
#[must_use]
pub fn cues(len: usize) -> Vec<Cue> {
    crate::pages::session(len)
        .into_iter()
        .enumerate()
        .map(|(n, heard)| {
            let turn = n / 4_800 % 3;
            Cue {
                mic: heard.mic,
                kick: heard.press.filter(|_| turn == 0),
                bass: heard.press.filter(|_| turn == 1),
                voice: heard.press.filter(|_| turn == 2),
                gain: heard.gain,
            }
        })
        .collect()
}
