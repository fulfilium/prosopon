//! Nanoseconds a sample, as the median of 15 rounds of 100 blocks of one second at 48 kHz: three composed audio
//! machines against the same code written by hand. The looper's core is timed by `clocked`'s `looper` example.

use std::hint::black_box;
use std::time::Instant;

use clocked::Runner;
use machines_measure::Audio;
use machines_measure::chain::{Chain, Hand, run_wired, tone, wired};
use machines_measure::combinators::Arrow;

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

fn main() {
    let input = tone(BLOCK);
    let mut output = vec![0.0; BLOCK];
    let mut audio = Runner::new(Audio);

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
}
