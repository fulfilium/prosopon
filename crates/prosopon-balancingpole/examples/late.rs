//! What readings that come late cost the push: `cargo run --release -p prosopon-balancingpole --example late`.
//!
//! `docs/late-values.md` holds what it printed. Each time is the least of many equal runs, so it is nearest to the work itself.

use std::array::from_fn;
use std::time::{Duration, Instant};

use clocked::{Clock, Runner, Timed};
use prosopon_balancingpole::belief::{Estimate, Met, Seen};
use prosopon_balancingpole::link::Weather;
use prosopon_balancingpole::parts::Push;
use prosopon_balancingpole::reading::{Pair, Reading};
use prosopon_balancingpole::toy::{Move, Toy, Trouble, Who};
use prosopon_balancingpole::world::{Body, Cart, Motor, Pole, Truth};
use scene::Time;

/// The turns before the one that is measured. The window is full then.
const FULL: u32 = 1500;
const RUNS: usize = 200;
const MINUTE: usize = 60_000;

fn at<C: Clock>(ms: u32) -> Time<C> {
    Time::ZERO + f64::from(ms) / 1000.0
}

/// What the push hears of a quiet second and a half: the motor at each turn, 200 leans and 30 pictures a second, and no pair
/// of times.
fn quiet() -> Estimate {
    let mut estimate = Estimate::new(Body::default());
    for ms in 0..FULL {
        let now = at(ms);
        let motor = Motor::Push(f64::from(ms % 7));
        estimate.hear(now, Seen::Did(Reading::new(now, motor)));
        if ms % 5 == 4 {
            estimate.hear(now, Seen::Lean(Reading::new(at(ms - 4), 0.01)));
        }
        if ms % 33 == 32 {
            estimate.hear(now, Seen::Place(Reading::new(at(ms - 32), 0.01)));
        }
        estimate.at(now);
    }
    estimate
}

/// How long `last` takes after `before`.
fn least(before: impl Fn(&mut Estimate), last: impl Fn(&mut Estimate)) -> Duration {
    (0..RUNS)
        .map(|_| {
            let mut estimate = quiet();
            before(&mut estimate);
            let from = Instant::now();
            last(&mut estimate);
            from.elapsed()
        })
        .min()
        .unwrap_or_default()
}

fn picture(late: u32) -> impl Fn(&mut Estimate) {
    move |estimate| {
        let seen = Seen::Place(Reading::new(at(FULL - late), 0.01));
        estimate.hear(at(FULL), seen);
    }
}

/// A first pair of times, which says that the clock of the angle is so many seconds behind that of the push.
fn beat(behind: f64) -> impl Fn(&mut Estimate) {
    move |estimate| {
        let to: Time<Push> = at(FULL);
        estimate.know(Met::Angle(Pair {
            there: at(FULL) + -behind,
            from: to + -0.0002,
            to,
        }));
    }
}

fn turn(estimate: &mut Estimate) {
    estimate.at(at(FULL));
}

/// The troubles that the page sets, for a minute.
fn troubles() -> Timed<Move> {
    let every = |every, first, who, trouble| {
        (first..MINUTE as u64)
            .step_by(every)
            .map(move |ms| (ms, Move::To(who, trouble)))
    };
    let once = MINUTE;
    every(once, 0, Who::Angle, Trouble::Drift(38))
        .chain(every(once, 0, Who::Picture, Trouble::Drift(-100)))
        .chain(every(once, 0, Who::Push, Trouble::Drift(62)))
        .chain(every(
            900,
            400,
            Who::Picture,
            Trouble::Way(Weather::Hold(120)),
        ))
        .chain(every(
            1300,
            700,
            Who::Picture,
            Trouble::Way(Weather::Lose(2)),
        ))
        .chain(every(1100, 900, Who::Push, Trouble::Miss(5)))
        .chain(every(3000, 1500, Who::Chooser, Trouble::Miss(2)))
        .collect()
}

/// The time of each turn of the whole toy in the page's minute, the shortest first.
fn minute() -> Vec<Duration> {
    let troubles = troubles();
    let runs: [Vec<Duration>; 5] = from_fn(|_| {
        let mut toy = Toy::new(Body {
            cart: Cart {
                place: 0.2,
                speed: 0.0,
            },
            pole: Pole {
                lean: 0.1,
                spin: 0.0,
            },
        });
        let mut runner = Runner::new(Truth);
        let mut shown = [toy.shown()];
        (0..MINUTE)
            .map(|_| {
                let from = Instant::now();
                runner.run_timed(&mut toy, &troubles, &mut shown);
                from.elapsed()
            })
            .collect()
    });
    let mut least: Vec<Duration> = (0..MINUTE)
        .map(|turn| runs.iter().map(|run| run[turn]).min().unwrap_or_default())
        .collect();
    least.sort();
    least
}

fn main() {
    println!("| a picture comes so many ms late | to put it in its place |\n|---|---|");
    for ms in [33, 100, 250, 500, 750, 980] {
        println!("| {ms} | {:.1?} |", least(|_| (), picture(ms)));
    }
    println!(
        "\nA pair of times comes, and all are placed again: {:.1?} when the leans stay in the same order, {:.1?} when each moves by half a second",
        least(|_| (), beat(0.0001)),
        least(|_| (), beat(0.5)),
    );
    println!(
        "The turn: {:.1?} when nothing came late, {:.1?} after a picture 980 ms late",
        least(|_| (), turn),
        least(picture(980), turn),
    );
    let minute = minute();
    let mean = minute.iter().sum::<Duration>() / 60_000;
    println!(
        "A turn of the whole toy in the page's minute: mean {mean:.1?}, 99th percentile {:.1?}, most {:.1?}",
        minute[MINUTE * 99 / 100],
        minute[MINUTE - 1],
    );
}
