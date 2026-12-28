//! The numbers of `docs/late-values.md`: `cargo run --release -p prosopon-balancingpole --example late`.
//!
//! The parts and the toy are compiled a second time here, on a belief that uses the sketch of the piece.

mod belief;
#[cfg(test)]
#[path = "../../src/laws.rs"]
mod laws;
#[path = "../../src/link.rs"]
#[allow(dead_code, reason = "this program uses a part of it")]
mod link;
mod log;
#[path = "../../src/parts.rs"]
#[allow(dead_code, reason = "this program uses a part of it")]
mod parts;
#[path = "../../src/reading.rs"]
#[allow(dead_code, reason = "this program uses a part of it")]
mod reading;
#[path = "../../src/belief.rs"]
#[allow(dead_code, reason = "this program uses a part of it")]
mod today;
#[path = "../../src/toy.rs"]
#[allow(dead_code, reason = "this program uses a part of it")]
mod toy;
#[path = "../../src/world.rs"]
#[allow(dead_code, reason = "this program uses a part of it")]
mod world;

use std::array::from_fn;

use clocked::{Runner, Timed};
use prosopon_balancingpole as shipped;
use scene::Time;

use belief::{Acts, Estimate, RUN, Seen, TURNS, Turn};
use link::Weather;
use reading::Reading;
use toy::{Move, Toy, Trouble, Who};
use world::{Body, Cart, Finger, Motor, Pole, Side, Truth};

type Schedule = Vec<(u64, Move)>;

const BOUNDS: [usize; 10] = [1, 2, 4, 8, 16, 32, 64, 128, 256, usize::MAX];

/// A small generator of numbers, so that each run of this program has the same schedules.
struct Dice(u64);
impl Dice {
    fn below(&mut self, most: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % most
    }
    fn small(&mut self, most: u16) -> u16 {
        u16::try_from(self.below(u64::from(most))).unwrap_or(most)
    }
    fn between(&mut self, from: f64, to: f64) -> f64 {
        from + (to - from) * f64::from(self.small(10_000)) / 10_000.0
    }
}

/// The troubles of the page, for so many milliseconds, with the picture as late as the person chose.
fn page(until: u64, late: u16) -> Schedule {
    let every = |every, at, who, trouble| {
        (at..until)
            .step_by(every)
            .map(move |ms| (ms, Move::To(who, trouble)))
    };
    let once = 1 << 40;
    let mut all: Schedule = every(once, 0, Who::Angle, Trouble::Drift(38))
        .chain(every(once, 0, Who::Picture, Trouble::Drift(-100)))
        .chain(every(once, 0, Who::Push, Trouble::Drift(62)))
        .chain(every(
            once,
            1,
            Who::Picture,
            Trouble::Way(Weather::Late(late)),
        ))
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
        .collect();
    all.sort_by_key(|&(ms, _)| ms);
    all
}

/// Up to twelve troubles and fingers in the first two seconds, as the laws of the toy draw them.
fn random(dice: &mut Dice) -> (Body, Schedule) {
    let body = Body {
        cart: Cart {
            place: dice.between(-0.5, 0.5),
            speed: 0.0,
        },
        pole: Pole {
            lean: dice.between(-0.2, 0.2),
            spin: 0.0,
        },
    };
    let mut all: Schedule = (0..dice.below(13))
        .map(|_| {
            let who = [Who::Angle, Who::Picture, Who::Chooser, Who::Push][dice.small(4) as usize];
            let happens = match dice.below(8) {
                0 => Move::Finger(Finger::Away),
                1..4 => Move::Finger(Finger::At {
                    across: dice.between(-1.0, 1.0),
                    up: dice.between(0.0, 1.0),
                    pushes: if dice.below(2) == 0 {
                        Side::Left
                    } else {
                        Side::Right
                    },
                }),
                4 => Move::To(who, Trouble::Way(Weather::Late(dice.small(2000)))),
                5 => Move::To(who, Trouble::Way(Weather::Hold(dice.small(500)))),
                6 => Move::To(who, Trouble::Way(Weather::Lose(dice.small(300)))),
                _ => Move::To(who, Trouble::Miss(dice.small(300))),
            };
            (dice.below(2000), happens)
        })
        .collect();
    all.sort_by_key(|&(ms, _)| ms);
    all.push((2000, Move::Finger(Finger::Away)));
    (body, all)
}

struct Life {
    turns: Vec<Turn>,
    /// When it fell.
    fell: Option<usize>,
    /// The furthest that it leaned after its first two seconds.
    leaned: f64,
}

fn live(most: usize, acts: Acts, body: Body, schedule: &Schedule, until: usize) -> Life {
    RUN.set((most, acts));
    TURNS.set(Vec::with_capacity(until + 1));
    let mut toy = Toy::new(body);
    let timed: Timed<Move> = schedule.iter().copied().collect();
    let mut shown = vec![toy.shown(); until];
    Runner::new(Truth).run_timed(&mut toy, &timed, &mut shown);
    Life {
        turns: TURNS.take(),
        fell: shown.iter().position(|shown| shown.world.body.lies()),
        leaned: shown
            .iter()
            .skip(2000)
            .map(|shown| shown.world.body.pole.lean.abs())
            .fold(0.0, f64::max),
    }
}

/// The mean, the 99th percentile and the most.
fn three(turns: &[Turn], of: impl Fn(&Turn) -> f64) -> [f64; 3] {
    let mut all: Vec<f64> = turns.iter().map(of).collect();
    all.sort_by(f64::total_cmp);
    let len = all.len();
    #[expect(clippy::cast_precision_loss, reason = "the counts are small")]
    let mean = all.iter().sum::<f64>() / len as f64;
    [mean, all[len * 99 / 100], all[len - 1]]
}

fn name(most: usize) -> String {
    if most == usize::MAX {
        "none".to_owned()
    } else {
        most.to_string()
    }
}

#[expect(clippy::cast_precision_loss, reason = "the counts are small")]
fn table(title: &str, runs: impl Fn(usize) -> Vec<Turn>) {
    println!("\n{title}");
    println!(
        "| bound | steps: mean | 99th | most | turns behind | longest behind | most held | not taken | µs: mean | 99th | most | most for the pairs |"
    );
    println!("|---|---|---|---|---|---|---|---|---|---|---|---|");
    for most in BOUNDS {
        // Each run does the same, so the least time of three is nearest to the work itself.
        let mut turns = runs(most);
        for _ in 0..2 {
            for (least, again) in turns.iter_mut().zip(runs(most)) {
                least.took = least.took.min(again.took);
                least.knew = least.knew.min(again.knew);
            }
        }
        let steps = three(&turns, |turn| turn.steps as f64);
        let took = three(&turns, |turn| turn.took as f64 / 1000.0);
        let knew = three(&turns, |turn| turn.knew as f64 / 1000.0);
        let behind = turns.iter().filter(|turn| turn.left > 0).count();
        let longest = turns
            .split(|turn| turn.left == 0)
            .map(<[Turn]>::len)
            .max()
            .unwrap_or(0);
        let held = turns.iter().map(|turn| turn.held).max().unwrap_or(0);
        let refused: usize = turns.iter().map(|turn| turn.refused).sum();
        println!(
            "| {} | {:.1} | {} | {} | {:.1} % | {longest} | {held} | {refused} | {:.1} | {:.1} | {:.1} | {:.1} |",
            name(most),
            steps[0],
            steps[1],
            steps[2],
            100.0 * behind as f64 / turns.len() as f64,
            took[0],
            took[1],
            took[2],
            knew[2],
        );
    }
}

/// Two seconds of readings straight into an estimate, where one picture comes after `late` milliseconds. In how many turns
/// it is whole again.
fn one_picture(most: usize, late: u32) -> usize {
    RUN.set((most, Acts::Was));
    TURNS.set(Vec::with_capacity(2000));
    let mut estimate = Estimate::new(Body::default());
    let at = |ms: u32| f64::from(ms) / 1000.0;
    for ms in 0..2000 {
        let now = Time::ZERO + at(ms);
        estimate.hear(now, Seen::Did(Reading::new(now, Motor::Push(at(ms % 7)))));
        if ms % 5 == 4 {
            estimate.hear(now, Seen::Lean(Reading::new(Time::ZERO + at(ms - 4), 0.01)));
        }
        if ms == 1200 {
            let then = Time::ZERO + at(ms - late);
            estimate.hear(now, Seen::Place(Reading::new(then, 0.01)));
        }
        estimate.at(now);
    }
    TURNS.take()[1200..]
        .iter()
        .take_while(|turn| turn.left > 0)
        .count()
}

fn main() {
    let stands = Body {
        cart: Cart {
            place: 0.2,
            speed: 0.0,
        },
        pole: Pole {
            lean: 0.1,
            spin: 0.0,
        },
    };

    // Without a bound the sketch is the toy that ships, bit for bit.
    let troubles = page(60_000, 0);
    let sketch = {
        RUN.set((usize::MAX, Acts::Was));
        let mut toy = Toy::new(stands);
        let timed: Timed<Move> = troubles.iter().copied().collect();
        let mut shown = vec![toy.shown(); 60_000];
        Runner::new(Truth).run_timed(&mut toy, &timed, &mut shown);
        format!(
            "{:?}",
            shown
                .iter()
                .map(|shown| shown.world.body)
                .collect::<Vec<_>>()
        )
    };
    println!(
        "page's minute as it ships: {}",
        if sketch == as_it_ships(60_000) {
            "the same bits"
        } else {
            "OTHER BITS"
        }
    );

    table("A minute of the page's troubles", |most| {
        live(most, Acts::Was, stands, &troubles, 60_000).turns
    });
    let mut dice = Dice(7);
    let drawn: [_; 100] = from_fn(|_| random(&mut dice));
    table("100 random schedules of four seconds", |most| {
        drawn
            .iter()
            .flat_map(|(body, schedule)| live(most, Acts::Was, *body, schedule, 4000).turns)
            .collect()
    });

    let turns = live(usize::MAX, Acts::Was, stands, &troubles, 60_000).turns;
    let met: usize = turns.iter().map(|turn| turn.met).sum();
    let leans: usize = turns.iter().map(|turn| turn.leans).sum();
    let others: usize = turns.iter().map(|turn| turn.others).sum();
    let pairs = turns.iter().filter(|turn| turn.knew > 0).count();
    println!(
        "\nBytes of one event with its state: {}, of the state alone: {}",
        Estimate::slot(),
        size_of::<today::State>()
    );
    println!(
        "\nStates made wrong in the page's minute: {met} by {pairs} turns with a pair of times, {leans} by leans, {others} by pictures and records of the motor"
    );

    println!("\nTurns behind after one late picture, with no pair of times after it");
    println!("| bound | 100 ms late | 500 ms | 980 ms |\n|---|---|---|---|");
    for most in BOUNDS {
        println!(
            "| {} | {} | {} | {} |",
            name(most),
            one_picture(most, 100),
            one_picture(most, 500),
            one_picture(most, 980)
        );
    }

    stays_up(stands, &troubles, &drawn);
}

fn stays_up(stands: Body, troubles: &Schedule, drawn: &[(Body, Schedule)]) {
    println!(
        "\nDoes it stay up: the page's minute with the picture 0 ms and 900 ms late (when it fell, or its furthest lean after 2 s), and how many of the 100 random lives are up after 4 s"
    );
    println!("| bound | acts on | page | page, 900 ms late | random |\n|---|---|---|---|---|");
    let late = page(60_000, 900);
    let late = &late;
    let survive = move |most, acts| {
        let end = |schedule| {
            let life = live(most, acts, stands, schedule, 60_000);
            match life.fell {
                Some(ms) => format!("fell at {ms} ms"),
                None => format!("up, {:.3}", life.leaned),
            }
        };
        let up = drawn
            .iter()
            .filter(|(body, schedule)| live(most, acts, *body, schedule, 4000).fell.is_none())
            .count();
        format!(
            "| {} | {acts:?} | {} | {} | {up} |",
            name(most),
            end(troubles),
            end(late)
        )
    };
    let mut lines = BOUNDS.map(|most| (most, String::new()));
    std::thread::scope(|all| {
        for (most, lines) in &mut lines {
            let most = *most;
            all.spawn(move || {
                *lines = [Acts::Was, Acts::Right, Acts::Not]
                    .map(|acts| survive(most, acts))
                    .join("\n");
            });
        }
    });
    for (_, lines) in lines {
        println!("{lines}");
    }
}

fn as_it_ships(until: usize) -> String {
    use shipped::link::Weather;
    use shipped::toy::{Move, Toy, Trouble, Who};
    use shipped::world::{Body, Cart, Pole};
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
    let timed: Timed<Move> = page(60_000, 0)
        .into_iter()
        .filter_map(|(ms, happens)| {
            let toy::Move::To(who, trouble) = happens else {
                return None;
            };
            let who = match who {
                toy::Who::Angle => Who::Angle,
                toy::Who::Picture => Who::Picture,
                toy::Who::Chooser => Who::Chooser,
                toy::Who::Push => Who::Push,
            };
            let trouble = match trouble {
                toy::Trouble::Drift(by) => Trouble::Drift(by),
                toy::Trouble::Miss(by) => Trouble::Miss(by),
                toy::Trouble::Way(link::Weather::Late(by)) => Trouble::Way(Weather::Late(by)),
                toy::Trouble::Way(link::Weather::Hold(by)) => Trouble::Way(Weather::Hold(by)),
                toy::Trouble::Way(link::Weather::Lose(by)) => Trouble::Way(Weather::Lose(by)),
            };
            Some((ms, Move::To(who, trouble)))
        })
        .collect();
    let mut shown = vec![toy.shown(); until];
    Runner::new(shipped::world::Truth).run_timed(&mut toy, &timed, &mut shown);
    format!(
        "{:?}",
        shown
            .iter()
            .map(|shown| shown.world.body)
            .collect::<Vec<_>>()
    )
}
