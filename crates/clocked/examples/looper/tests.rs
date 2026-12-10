//! The looper passes the law kit, runs ten seconds on its clocks with a frame and a block allocating nothing, and
//! replays exactly from what crossed between its clocks on two threads. Its panel's behaviours and layers pass the
//! scene's laws.

use std::num::NonZeroUsize;
use std::thread;
use std::time::Duration;

use clocked::laws::{self, Recorded};
use clocked::{Fixed, Full, Gone, Machine, Pool, Readout, Reset, Runner};
use scene::Time;

use super::panel::{Boxes, PLACES, Seen, Typing, centre, head, meter};
use super::{
    Audio, BLOCK, Band, Drawn, Frame, Look, Looper, Meter, Mode, Panel, Ramp, Reading, SCRIPT,
    Sent, Take, cues, session, slew, tone, wired,
};

#[test]
fn the_parts_keep_the_laws_of_composition() {
    let heard = session(20_000);
    let presses: Vec<_> = heard.iter().map(|h| (h.mic, h.press)).collect();
    laws::pipe_associates(Take::empty, Meter::default, Meter::default, &presses);
    laws::product_has_unit(Take::empty, &presses);
    let pairs: Vec<_> = heard
        .iter()
        .map(|h| ((h.mic, h.press), (-h.mic, h.press)))
        .collect();
    laws::pipe_interchanges_with_product(
        Take::empty,
        Meter::default,
        Take::empty,
        Meter::default,
        &pairs,
    );
    let triples: Vec<_> = heard
        .iter()
        .map(|h| ((h.mic, h.press), (h.mic, h.gain), h.mic))
        .collect();
    laws::product_associates(Take::empty, Ramp::unity, Meter::default, &triples);
    let mics: Vec<_> = heard.iter().map(|h| h.mic).collect();
    let ramp = |x: f32, now: f32| (x * slew(now, 0.5), slew(now, 0.5));
    laws::delay_slides(ramp, |now| 0.5 * now, 1.0, &mics);
    laws::reading_is_pure(Looper::new, 3, &heard);
}

#[test]
fn a_reset_answers_as_new_and_allocates_nothing() {
    let heard = session(30_000);
    let (before, after) = heard.split_at(20_000);
    laws::reset_is_fresh(Looper::new, Looper::reading, before, after);

    let cues = cues(30_000);
    let (before, after) = cues.split_at(17_000);
    laws::reset_is_fresh(Band::new, Band::reading, before, after);
}

#[test]
fn the_pool_answers_full_and_gone_and_allocates_nothing() {
    let mut bank = Pool::<Take, 2>::new(Take::empty);
    let ((), taken) = laws::allocations(|| {
        let first = bank.spawn().expect("a free slot");
        bank.spawn().expect("a second free slot");
        assert_eq!(bank.spawn(), Err(Full(())));
        assert_eq!(bank.free(first), Ok(()));
        assert!(bank.get(first).is_err());
        let again = bank.spawn().expect("the freed slot");
        assert_ne!(
            again, first,
            "a freed id stays gone when its slot is spawned again"
        );
        assert_eq!(bank.free(first), Err(Gone));
        bank.reset();
        assert_eq!(bank.free(again), Err(Gone), "a reset frees every slot");
    });
    assert_eq!(taken, 0);
}

#[test]
fn the_fixed_step_counts_the_same_however_time_is_split() {
    let make = || Fixed::new(Runner::new(Audio), NonZeroUsize::new(4_800).expect("not 0"));
    let frames: Vec<u64> = (0..600u64)
        .map(|n| 16_666_667 + n * 7_919 % 2_000_000)
        .collect();
    laws::fixed_step_ignores_the_split(make, &frames);
    let total: u64 = frames.iter().sum();
    laws::fixed_step_ignores_the_split(make, &[total]);
    laws::fixed_step_ignores_the_split(make, &vec![1; 100_000]);
    laws::fixed_step_ignores_the_split(make, &[total / 3, 1, total / 3, 250_000_000]);
}

/// `total` audio ticks, driven by frames of uneven length through the fixed step and cut into the sound card's
/// blocks. Every sixth frame from the second the host's pointer goes down on the next button of the script, which the
/// scene the frame before drew answers with its press; the typesetter steps once after each frame. Answers how many allocations the blocks and the
/// frames made; `each` sees the panel and what it drew after each frame, uncounted.
fn play(total: usize, mut each: impl FnMut(&Panel, Drawn, bool)) -> usize {
    let (mut sound, mut panel, mut typesetter) = wired();
    let mut fixed = Fixed::new(Runner::new(Audio), NonZeroUsize::new(4_800).expect("not 0"));
    let (mut frames, mut typing) = (Runner::new(Frame), Runner::new(Typing));
    let mic = tone(total);
    let mut out = vec![0.0; total];
    let (mut done, mut frame, mut now, mut taken) = (0, 0, 0, 0);
    while done < total {
        let elapsed = 16_666_667 + frame as u64 * 7_919 % 2_000_000;
        now += elapsed;
        let pointer = (frame % 6 == 1).then(|| centre(SCRIPT[frame / 6 % SCRIPT.len()]));
        let (drawn, made) = laws::allocations(|| {
            let due = fixed.advance(elapsed);
            assert_eq!(due.dropped, 0);
            let mut ticks = due.ticks;
            while !ticks.is_empty() && done < total {
                let len = BLOCK.get().min(ticks.len()).min(total - done);
                let (block, rest) = ticks.split_at(len);
                sound.run(block, &mic[done..done + len], &mut out[done..done + len]);
                (done, ticks) = (done + len, rest);
            }
            frames.step(
                &mut panel,
                Look {
                    now: Time::from_nanos(now),
                    pointer,
                },
            )
        });
        taken += made;
        typing.step(&mut typesetter, ());
        each(&panel, drawn, pointer.is_some());
        frame += 1;
    }
    assert!(out.iter().any(|&x| x != 0.0));
    taken
}

/// Ten seconds of the looper and its panel allocate nothing after start, and each press the pointer makes lands on a
/// button and is queued.
#[test]
fn ten_seconds_on_three_clocks_allocate_nothing() {
    let mut seen = [Mode::Empty; 64];
    let mut frame = 0;
    let taken = play(10 * 48_000, |_, drawn, pressed| {
        let sent = if pressed { Sent::Queued } else { Sent::Nothing };
        assert_eq!(drawn.sent, sent, "at frame {frame}");
        seen[frame % 64] = drawn.reading.mode;
        frame += 1;
    });
    assert_eq!(taken, 0);
    assert!(
        seen.iter()
            .any(|mode| matches!(mode, Mode::Overdubbing { .. }))
    );
}

/// The panel's meter and play head sample the same at any increasing ticks of the audio clock, at 60 Hz, at 120 Hz,
/// at every tick and at uneven gaps; and its layers, typeset a frame behind, paint as a fresh typesetting would.
#[test]
fn the_panel_keeps_the_laws_of_its_scene() {
    let read = |mode, level| Seen {
        at: Time::from_nanos(250_000_000),
        reading: Reading { mode, level },
    };
    let seens = [
        read(
            Mode::Playing {
                len: 9_000,
                at: 8_500,
            },
            0.8,
        ),
        read(Mode::Recording { len: 100 }, 1.3),
        read(Mode::Overdubbing { len: 48_000, at: 0 }, 0.0),
        read(Mode::Stopped { len: 9_000 }, 0.5),
    ];
    let gaps = [
        vec![1; 30_000],
        vec![800; 120],
        vec![400; 240],
        (0..400).map(|n| 1 + n * 7_919 % 1_200).collect(),
    ];
    for seen in seens {
        for gaps in &gaps {
            scene::laws::sampling_commutes(
                || Runner::new(Audio),
                || meter(seen),
                || head(seen),
                |level, head| (level * 2.0, head),
                gaps,
            );
        }
    }

    // The panel's own memo with a typesetter that keeps up; then a small one, with fewer slots than the panel's nine
    // labels and a queue shorter than a frame's asks, whose typesetter makes a layer every eighth frame.
    let mut scenes = Vec::new();
    play(3 * 48_000, |panel, _, _| scenes.push(panel.scene().clone()));
    let runners = || (Runner::new(Typing), Runner::new(Frame));
    let (typing, frames) = runners();
    scene::laws::painting_is_fresh::<_, _, _, _, 8, 16, PLACES>(
        typing,
        frames,
        || Boxes,
        &scenes,
        |_| 1,
    );
    let (typing, frames) = runners();
    let slow = |n| usize::from(n % 8 == 7);
    scene::laws::painting_is_fresh::<_, _, _, _, 2, 7, PLACES>(
        typing,
        frames,
        || Boxes,
        &scenes,
        slow,
    );
}

/// The sound card and the panel on threads of their own: what each press crossed into is nondeterministic, so the
/// audio side records what it heard, and a looper replayed from that record answers as the live one did.
#[test]
fn a_replay_from_what_crossed_is_exact() {
    const TICKS: usize = 48_000;
    let (mut sound, mut panel, _) = wired();
    let audio = thread::spawn(move || {
        let mut runner = Runner::new(Audio);
        let mic = tone(TICKS);
        let mut out = vec![0.0; TICKS];
        let mut tape = Vec::with_capacity(TICKS);
        for (mic, out) in mic.chunks(BLOCK.get()).zip(out.chunks_mut(BLOCK.get())) {
            for (t, &x, o) in runner.block(mic.len()).each(mic, out) {
                let heard = sound.hear(t, x);
                *o = sound.looper.step(t, heard);
                tape.push(Recorded {
                    input: heard,
                    output: *o,
                    observed: sound.looper.reading(),
                });
            }
            thread::sleep(Duration::from_micros(50));
        }
        tape
    });
    let mut frames = Runner::new(Frame);
    for press in SCRIPT.into_iter().cycle().take(40) {
        let look = Look {
            now: Time::ZERO,
            pointer: Some(centre(press)),
        };
        frames.step(&mut panel, look);
        thread::sleep(Duration::from_micros(500));
    }
    let tape = audio.join().expect("the audio thread finishes");
    assert!(tape.iter().any(|tick| tick.input.press.is_some()));
    laws::replay_is_exact(Looper::new, Looper::reading, &tape);
}
