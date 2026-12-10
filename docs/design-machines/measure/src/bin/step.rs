//! Nanoseconds a sample, as the median of 15 rounds of 100 blocks of one second at 48 kHz: three composed audio
//! machines against the same code written by hand, then the looper's core as each candidate page writes it, then
//! one frame of its painter.

use std::hint::black_box;
use std::time::Instant;

use machines_measure::chain::{Chain, Hand, run_wired, tone, wired};
use machines_measure::combinators::Arrow;
use machines_measure::looper::{Heard, Mode, Played, Reading};
use machines_measure::pages::{Look, held, plain, session};
use machines_measure::{Audio, Frame, Readout, Runner};

const BLOCK: usize = 48_000;
const BLOCKS: u32 = 100;
const ROUNDS: usize = 15;

/// The median over rounds of `block`'s time, in nanoseconds a sample.
fn timed(mut block: impl FnMut()) -> f64 {
    let mut rounds: Vec<f64> = (0..ROUNDS)
        .map(|_| {
            let start = Instant::now();
            for _ in 0..BLOCKS {
                block();
            }
            start.elapsed().as_secs_f64() * 1e9 / f64::from(BLOCKS) / 48_000.0
        })
        .collect();
    rounds.sort_by(f64::total_cmp);
    rounds[ROUNDS / 2]
}

fn sound<M: Arrow<In = Heard, Out = Played>>(
    machine: &M,
    state: &mut M::State,
    heard: &[Heard],
    out: &mut [Played],
) {
    for (h, o) in heard.iter().zip(out.iter_mut()) {
        *o = machine.step(state, *h);
    }
}

fn main() {
    let input = tone(BLOCK);
    let mut output = vec![0.0; BLOCK];
    let mut audio = Runner::<Audio>::default();

    let mut chain = Box::new(Chain::new());
    let arrows = wired();
    let mut arrows_state = Box::new(arrows.start());
    let mut hand = Box::new(Hand::start());
    println!(
        "state: plain {} bytes, wired {} bytes, by hand {} bytes",
        size_of_val(&*chain),
        size_of_val(&*arrows_state),
        size_of_val(&*hand)
    );
    let plain_ns = timed(|| audio.run(&mut *chain, black_box(&input), black_box(&mut output)));
    let wired_ns = timed(|| {
        run_wired(
            &arrows,
            &mut arrows_state,
            black_box(&input),
            black_box(&mut output),
        );
    });
    let fields = timed(|| hand.run(black_box(&input), black_box(&mut output)));
    let locals = timed(|| hand.run_in_registers(black_box(&input), black_box(&mut output)));
    println!("three machines, plain structs: {plain_ns:.3} ns a sample");
    println!("three machines, combinators: {wired_ns:.3} ns a sample");
    println!("by hand, state in fields: {fields:.3} ns a sample");
    println!("by hand, state in locals: {locals:.3} ns a sample");

    let heard = session(BLOCK);
    let quiet = Played {
        out: 0.0,
        reading: Reading {
            mode: Mode::Empty,
            level: 0.0,
        },
    };
    let mut played = vec![quiet; BLOCK];
    let looper = machines_measure::pages::wired::looper();
    let mut looper_state = Box::new(looper.start());
    let wired_ns = timed(|| {
        sound(
            &looper,
            &mut looper_state,
            black_box(&heard),
            black_box(&mut played),
        );
    });
    let mut running = Box::new(held::Looper.start());
    let held_ns = timed(|| {
        sound(
            &held::Looper,
            &mut running,
            black_box(&heard),
            black_box(&mut played),
        );
    });
    let mut looper = Box::new(plain::Looper::new());
    let mut sounded = vec![0.0; BLOCK];
    // The sound card asks for blocks of 256 samples; after each the runner publishes one reading.
    let plain_ns = timed(|| {
        for (h, o) in heard.chunks(256).zip(sounded.chunks_mut(256)) {
            audio.run(&mut *looper, black_box(h), black_box(o));
            black_box(looper.reading());
        }
    });
    println!("looper, wired by combinators: {wired_ns:.3} ns a sample");
    println!("looper, state held by the runner: {held_ns:.3} ns a sample");
    println!("looper, plain structs, a reading a block of 256: {plain_ns:.3} ns a sample");

    let cues = machines_measure::records::cues(BLOCK);
    let (mut derived, mut kinded, mut plain, mut array) = machines_measure::records::bands();
    let mut mixed = vec![0.0; BLOCK];
    let derived_ns = timed(|| audio.run(&mut derived, black_box(&cues), black_box(&mut mixed)));
    let kinded_ns = timed(|| audio.run(&mut kinded, black_box(&cues), black_box(&mut mixed)));
    let plain_ns = timed(|| audio.run(&mut plain, black_box(&cues), black_box(&mut mixed)));
    let array_ns = timed(|| audio.run(&mut array, black_box(&cues), black_box(&mut mixed)));
    println!("band of three loops, derived: {derived_ns:.3} ns a sample");
    println!("band of three loops, kinded: {kinded_ns:.3} ns a sample");
    println!("band of three loops, plain: {plain_ns:.3} ns a sample");
    println!("band of three loops, array: {array_ns:.3} ns a sample");

    let mut frames = Runner::<Frame>::default();
    let mut painter = plain::Painter::default();
    let look = Look {
        reading: Reading {
            mode: Mode::Playing { len: 10, at: 3 },
            level: 0.5,
        },
        pointer: Some((40.0, 20.0)),
    };
    let count = 100_000u32;
    let start = Instant::now();
    for _ in 0..count {
        black_box(frames.step(&mut painter, black_box(look)));
    }
    println!(
        "painter, one frame of the control page: {:.0} ns",
        start.elapsed().as_secs_f64() * 1e9 / f64::from(count)
    );
}
