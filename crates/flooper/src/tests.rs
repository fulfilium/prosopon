//! The audio path allocates nothing; the fold of the log is the state the audio thread has; and the loop the log
//! names is the loop the audio thread plays.

use clocked::laws::{self, Counting};
use clocked::{Runner, Tick};

use crate::clocks::{Capture, Card, Control, Frame, Stepped};
use crate::log::{Audio, Decision, Phase, Press, Replica, TAPE};
use crate::wire::{Wired, wired};

#[global_allocator]
static COUNTING: Counting = Counting;

type Audio48 = Card<Stepped>;

const BLOCK: usize = 256;

/// The presses a session makes, by the block they land in: record two seconds, play, overdub for a loop and a half,
/// play, a gain, stop, and a recording left to fill the tape.
const SCRIPT: [(usize, Press); 10] = [
    (10, Press::Record),
    (390, Press::Stop),
    (400, Press::Play),
    (500, Press::Overdub),
    (900, Press::Play),
    (950, Press::Gain(0.5)),
    (1_000, Press::Stop),
    (1_010, Press::Record),
    (1_011, Press::Play),
    (1_020, Press::Record),
];

/// The session on the stepping driver, until the recording that fills the tape has: the microphone's tone crosses to
/// the sound card, the presses of the script cross from the window, and the writer drains between blocks. `each`
/// sees the wiring after each block. Answers the allocations the audio and window sides made.
fn play(mut each: impl FnMut(&Wired<Audio48>)) -> usize {
    let mut wired = wired::<Audio48>();
    let card = Card::<Stepped>::new();
    let (mut audio, mut control) = (Runner::new(card), Runner::new(Control));
    let (mut capture, mut frames) = (Runner::new(Capture), Runner::new(Frame));
    let mut out = [0.0; BLOCK];
    control.step(&mut wired.writer, ());
    let mut taken = 0;
    for block in 0..1_800 {
        for t in capture.block(BLOCK) {
            let x = tone(t);
            assert!(
                wired.mic.push(t, x).is_ok(),
                "the microphone's queue has room"
            );
        }
        let ((), made) = laws::allocations(|| {
            for t in frames.block(1) {
                for (_, press) in SCRIPT.iter().filter(|(at, _)| *at == block) {
                    assert!(wired.presses.push(t, *press).is_ok());
                }
            }
            audio.run(&mut wired.sound, &[(); BLOCK], &mut out);
        });
        taken += made;
        control.step(&mut wired.writer, ());
        each(&wired);
    }
    taken
}

fn tone(t: Tick<Capture>) -> f32 {
    #[allow(clippy::cast_precision_loss)]
    let seconds = t.n() as f32 / 48_000.0;
    (seconds * 440.0 * std::f32::consts::TAU).sin()
}

/// Ten seconds of presses, loops sealed and a full tape make no allocation on the audio and window sides.
#[test]
fn the_audio_path_allocates_nothing() {
    assert_eq!(play(|_| {}), 0);
}

/// After every block, the fold of the log is the state the audio thread has, and a loop at rest is the blob the log
/// names for it. The writer lags the audio thread by what is still in its queue, so the check follows its drain.
#[test]
fn the_fold_of_the_log_is_the_state_the_audio_thread_has() {
    let mut full = false;
    play(|wired| {
        let replica = Replica::fold(wired.writer.log());
        assert_eq!(replica.state, wired.sound.state());
        match (replica.state.phase, replica.audio) {
            (
                Phase::Stopped { len } | Phase::Playing { len, .. },
                Audio::Named { len: named, audio },
            ) => {
                assert_eq!(named, len);
                let blob = wired
                    .writer
                    .blobs()
                    .get(audio)
                    .expect("the log names a kept blob");
                assert_eq!(blob, &wired.sound.tape()[..len.get()]);
            }
            (Phase::Stopped { .. } | Phase::Playing { .. }, Audio::Unnamed) => {
                panic!("a loop at rest has a name")
            }
            (Phase::Empty | Phase::Recording { .. } | Phase::Overdubbing { .. }, _) => {}
        }
        full |= wired.writer.log().entries().iter().any(
            |entry| matches!(entry.decision, Decision::Length { len, .. } if len.get() == TAPE),
        );
    });
    assert!(full, "the tape filled and its loop was sealed");
}
