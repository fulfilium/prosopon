//! The six laws, each as the test with its name. A run that breaks one is printed as its shrunk schedule.

use std::cell::RefCell;
use std::rc::Rc;

use clocked::laws::{Counting, allocations, recorded, replay_is_exact};
use clocked::{Machine, Periodic, Runner, Tick, Timed};
use proptest::prelude::*;
use scene::Time;

use crate::belief::{Belief, Estimate, Met, Seen, WINDOW};
use crate::link::{Newest, Weather, link};
use crate::parts::{Angle, LEAN_WITHIN, Push, Told};
use crate::reading::{Age, DRIFT, Moment, Pair, Reading, Turn};
use crate::toy::{Move, Now, Shown, Toy, Trouble, Who, acting, part};
use crate::world::{Body, Cart, Finger, Motor, Pole, Side, Truth, World};

#[global_allocator]
static COUNTING: Counting = Counting;

/// Troubles and fingers come in the first two seconds of a run. What a trouble leaves behind stays.
const TROUBLED_TENTHS: usize = 20;
const TROUBLED: u64 = 100 * TROUBLED_TENTHS as u64;

fn weather() -> impl Strategy<Value = Weather> {
    prop_oneof![
        (0..2000_u16).prop_map(Weather::Late),
        (0..500_u16).prop_map(Weather::Hold),
        prop_oneof![0..300_u16, Just(u16::MAX)].prop_map(Weather::Lose),
    ]
}

fn trouble() -> impl Strategy<Value = Trouble> {
    prop_oneof![
        3 => weather().prop_map(Trouble::Way),
        1 => any::<i8>().prop_map(Trouble::Drift),
        1 => prop_oneof![0..300_u16, Just(u16::MAX)].prop_map(Trouble::Miss),
    ]
}

fn finger() -> impl Strategy<Value = Finger> {
    prop_oneof![
        Just(Finger::Away),
        (
            -1.0..1.0,
            0.0..1.0,
            prop_oneof![Just(Side::Left), Just(Side::Right)]
        )
            .prop_map(|(across, up, pushes)| Finger::At { across, up, pushes }),
    ]
}

fn who() -> impl Strategy<Value = Who> {
    prop_oneof![
        Just(Who::Angle),
        Just(Who::Picture),
        Just(Who::Chooser),
        Just(Who::Push),
    ]
}

fn schedule() -> impl Strategy<Value = Vec<(u64, Move)>> {
    let happens = prop_oneof![
        finger().prop_map(Move::Finger),
        (who(), trouble()).prop_map(|(who, trouble)| Move::To(who, trouble)),
    ];
    prop::collection::vec((0..TROUBLED, happens), 0..12)
}

fn body() -> impl Strategy<Value = Body> {
    (-1.2..1.2, -1.5..1.5, -1.5..1.5, -4.0..4.0).prop_map(|(place, speed, lean, spin)| Body {
        cart: Cart { place, speed },
        pole: Pole { lean, spin },
    })
}

/// How a run has to end.
#[derive(Clone, Copy, Debug)]
enum End {
    Up,
    AtRest,
    UpOrAtRest,
}

/// Anything may happen, or the angle stops coming too, or the pole stands and only the chooser, which it does not need,
/// is in trouble.
fn run() -> impl Strategy<Value = (End, Body, Vec<(u64, Move)>)> {
    let stands = (-0.5..0.5, -0.2..0.2).prop_map(|(place, lean)| Body {
        cart: Cart { place, speed: 0.0 },
        pole: Pole { lean, spin: 0.0 },
    });
    let silent = schedule().prop_map(|mut schedule| {
        let lose = Trouble::Way(Weather::Lose(u16::MAX));
        schedule.push((TROUBLED - 1, Move::To(Who::Angle, lose)));
        schedule
    });
    let chooser = trouble().prop_map(|trouble| Move::To(Who::Chooser, trouble));
    prop_oneof![
        3 => (Just(End::UpOrAtRest), body(), schedule()),
        1 => (Just(End::AtRest), body(), silent),
        1 => (Just(End::Up), stands, prop::collection::vec((0..TROUBLED, chooser), 0..12)),
    ]
}

/// The shows of a toy that starts as `body`, a tenth of a second at a time.
fn tenths(body: Body, schedule: &[(u64, Move)]) -> impl Iterator<Item = Vec<Shown>> {
    let mut toy = Toy::new(body);
    let mut runner = Runner::new(Truth);
    let away = (TROUBLED, Move::Finger(Finger::Away));
    let schedule: Timed<Move> = schedule.iter().copied().chain([away]).collect();
    std::iter::from_fn(move || {
        let mut shown = vec![toy.shown(); 100];
        runner.run_timed(&mut toy, &schedule, &mut shown);
        Some(shown)
    })
}

/// What the belief is told: a member of one of its two sets.
#[derive(Clone, Copy, Debug)]
enum Fact {
    Seen(Seen),
    Met(Met),
}

/// A fact of the first 600 ms, and when it comes.
#[derive(Clone, Copy, Debug)]
struct Late {
    which: usize,
    /// So many milliseconds after it was made.
    by: u32,
}

fn late() -> impl Strategy<Value = Late> {
    // Where a clock is known to some milliseconds, so is the end of the window.
    let by = prop_oneof![4 => 1..985_u32, 1 => 1015..2000_u32];
    (0..220_usize, by).prop_map(|(which, by)| Late { which, by })
}

/// What a beat of the angle and one of the picture say at a millisecond. Their clocks run a little slow and a little fast.
fn beats(ms: u32) -> [(u32, Fact); 2] {
    let to = Time::ZERO + f64::from(ms) / 1000.0;
    let from = to + -0.005;
    let there = f64::from(ms.saturating_sub(3)) / 1000.0;
    let (slow, fast) = (Time::ZERO + there * 0.999, Time::ZERO + there * 1.001);
    [
        Met::Angle(Pair {
            there: slow,
            from,
            to,
        }),
        Met::Picture(Pair {
            there: fast,
            from,
            to,
        }),
    ]
    .map(|met| (ms, Fact::Met(met)))
}

/// What there is to hear of 600 ms, with the millisecond in which each was true. A map has more beats than it keeps.
fn facts() -> Vec<(u32, Fact)> {
    fn at<C: Periodic>(n: u32) -> Time<C> {
        Time::ZERO + f64::from(n) / f64::from(C::RATE)
    }
    let wave = |n: u32| (f64::from(n) / 9.0).sin() / 10.0;
    let leans = (0..120).map(|n| (n * 5, Seen::Lean(Reading::new(at(n), wave(n)))));
    let places = (0..18).map(|n| (n * 100 / 3, Seen::Place(Reading::new(at(n), wave(n)))));
    let motors = (0..42).map(|n| {
        let motor = Motor::Push(50.0 * wave(n));
        (n * 14, Seen::Did(Reading::new(at(n * 14), motor)))
    });
    let seen = leans.chain(places).chain(motors);
    let beats = (1..=20).flat_map(|n| beats(30 * n));
    seen.map(|(ms, seen)| (ms, Fact::Seen(seen)))
        .chain(beats)
        .collect()
}

/// The belief after 2.6 s, when the facts come as `comes` says, and how many were refused.
fn heard(comes: &[(u32, Fact)]) -> (Belief, u64) {
    let mut estimate = Estimate::new(Body::default());
    let mut belief = estimate.at(Time::ZERO);
    for ms in 0..=2600_u32 {
        let now = Time::ZERO + f64::from(ms) / 1000.0;
        let on_time = (ms > 1000 && ms % 125 == 5).then(|| beats(ms));
        for &(_, fact) in comes
            .iter()
            .chain(on_time.iter().flatten())
            .filter(|&&(at, _)| at == ms)
        {
            match fact {
                Fact::Seen(seen) => estimate.hear(now, seen),
                Fact::Met(met) => estimate.know(met),
            }
        }
        // Asking settles, so both runs are asked at the same moments.
        if ms % 20 == 0 {
            belief = estimate.at(now);
        }
    }
    (belief, estimate.refused())
}

/// It says when its turn is.
struct Watch<C>(C);
impl<C: Periodic + Copy> Machine for Watch<C> {
    type Clock = C;
    type In<'t> = ();
    type Out = Time<C>;
    fn step(&mut self, turn: Tick<C>, (): ()) -> Time<C> {
        Time::of(turn)
    }
}

/// What a clock shows after each millisecond, by the drifts that a schedule gives it.
fn shows(who: Who, schedule: &[(u64, Move)], until: u64) -> Vec<f64> {
    let (mut shows, mut fast) = (0.0, 0.0);
    (0..until)
        .map(|ms| {
            let now = shows;
            for &(_, happens) in schedule.iter().filter(|&&(at, _)| at == ms) {
                if let Move::To(to, Trouble::Drift(eights)) = happens
                    && to == who
                {
                    fast = 8.0 * f64::from(eights) / 1e6;
                }
            }
            shows += (1.0 + fast) / 1000.0;
            now
        })
        .collect()
}

/// What the clock of the push shows when the clock of the angle shows `there`.
fn exactly(there: f64, angle: &[f64], push: &[f64]) -> f64 {
    let after = angle.partition_point(|&shown| shown < there).max(1);
    let part = (there - angle[after - 1]) / (angle[after] - angle[after - 1]);
    push[after - 1] + part * (push[after] - push[after - 1])
}

fn is_up(shown: &Shown) -> bool {
    shown.world.body.pole.lean.abs() < 0.2
}

fn is_at_rest(shown: &Shown) -> bool {
    shown.world.body.cart.speed == 0.0
}

proptest! {
    // `PROPTEST_CASES=2500` asks for ten thousand, as a change to the belief or the parts should.
    #![proptest_config(ProptestConfig::with_cases(ProptestConfig::default().cases * 4))]

    /// 1. In whatever order the same readings come, inside the window, the belief is the same, bit for bit. One that is
    /// older than the window is refused and counted once. The beats too may come in any order until the first reading
    /// is settled.
    #[test]
    fn order(late in prop::collection::vec(late(), 0..40)) {
        let facts = facts();
        let (mut comes, mut in_time) = (facts.clone(), facts.clone());
        for &Late { which, by } in &late {
            let (made, fact) = facts[which];
            comes[which].0 = match fact {
                Fact::Seen(_) => made + by,
                Fact::Met(_) => (made + by).min(1000),
            };
        }
        let refused = |which: usize| f64::from(comes[which].0 - facts[which].0) > 1000.0 * WINDOW;
        let count = (0..facts.len()).map(|which| u64::from(refused(which))).sum::<u64>();
        let mut which = 0;
        in_time.retain(|_| {
            which += 1;
            !refused(which - 1)
        });
        let (belief, refusals) = heard(&comes);
        prop_assert_eq!(belief, heard(&in_time).0);
        prop_assert_eq!(refusals, count);
    }

    /// 2. At each of its turns the push takes only a lean that is as young as it said.
    #[test]
    fn age(body in body(), schedule in schedule()) {
        for (tenth, shown) in tenths(body, &schedule).take(30).enumerate() {
            for (ms, Shown { said, .. }) in shown.into_iter().enumerate() {
                let now = said.when().at;
                if let Age::Fresh(Told { motor: Motor::Push(_), seen, .. }) = said.within(now, 0.0) {
                    let old = now - seen.at + seen.off;
                    prop_assert!(old <= LEAN_WITHIN, "{old} s old at {} ms", tenth * 100 + ms);
                }
            }
        }
    }

    /// 3. Two clocks that each drift by a thousandth or so: a time that is brought from one to the other is wrong by at
    /// most what the reader is told, and that is at most 3 ms and a four-hundredth of the time in which no beat was heard.
    #[test]
    fn clocks(schedule in schedule()) {
        let (air, ear) = link::<Angle, Push, Time<Angle>>(4, 1);
        let (away, _nobody) = link::<Push, Angle, Reading<Push, Turn<Time<Angle>>>>(1, 1);
        let heard = Rc::new(RefCell::new(Vec::new()));
        let hears = heard.clone();
        let mut parts = [
            part(Who::Angle, Watch(Angle), |_| (), air),
            acting(Who::Push, Newest::new(ear), |_| (), away, move |_, _, newest| {
                hears.borrow_mut().push(newest);
            }),
        ];
        let until = 3000;
        let timed: Timed<Move> = schedule.iter().copied().collect();
        let mut world = World::new(Body::default());
        let mut said = Toy::new(Body::default()).shown().said;
        let mut runner = Runner::new(Truth);
        for _ in 0..until {
            let tick = runner.tick();
            for part in &mut parts {
                part(&mut Now { tick, moves: timed.at(tick), world: &mut world, said: &mut said });
            }
        }
        let silent: f64 = schedule.iter().map(|&(_, happens)| match happens {
            Move::To(Who::Angle, Trouble::Way(Weather::Lose(count))) => f64::from(count) / 200.0,
            Move::To(Who::Push, Trouble::Miss(count)) => f64::from(count) / 1000.0,
            Move::To(..) | Move::Finger(_) => 0.0,
        }).sum();
        // The run ends after three seconds, whatever was to be lost after that.
        let most = 0.003 + DRIFT * (0.125 + silent.min(3.0));
        let angle = shows(Who::Angle, &schedule, until);
        let push = shows(Who::Push, &schedule, until);
        for newest in heard.borrow().iter().filter_map(|newest| newest.done()) {
            let Moment { at, off } = newest.when();
            let Age::Fresh(there) = newest.within(at, f64::INFINITY) else { unreachable!() };
            let wrong = (at - Time::ZERO) - exactly(there - Time::ZERO, &angle, &push);
            prop_assert!(wrong.abs() <= off + 1e-9, "{there:?} is wrong by {wrong}, and was said to be by {off}");
            prop_assert!(off <= most, "{there:?} may be wrong by {off}, more than {most}");
        }
    }

    /// 4. From every state the pole is up, or the cart is at rest, for a whole second at the end. When the angle
    /// has stopped coming it is at rest. A pole that stands stays up without the chooser.
    #[test]
    fn rest((end, body, schedule) in run()) {
        let (up, still) = tenths(body, &schedule)
            .take(120)
            .skip(110)
            .fold((true, true), |(up, still), shown| {
                (up && shown.iter().all(is_up), still && shown.iter().all(is_at_rest))
            });
        prop_assert!(match end {
            End::Up => up,
            End::AtRest => still,
            End::UpOrAtRest => up || still,
        }, "not so after 12 s");
    }
}

proptest! {
    /// 5. One recording is one run.
    #[test]
    fn replay(body in body(), schedule in schedule()) {
        let timed: Timed<Move> = schedule.into_iter().collect();
        let mut runner = Runner::new(Truth);
        let moves: Vec<&[Move]> = (0..3000).map(|_| timed.at(runner.tick())).collect();
        let tape = recorded(Toy::new(body), Toy::shown, &moves);
        replay_is_exact(|| Toy::new(body), Toy::shown, &tape);
    }

    /// 6. After the start nothing is allocated.
    #[test]
    fn nothing_is_allocated(body in body(), schedule in schedule()) {
        let mut toy = Toy::new(body);
        let mut shown = vec![toy.shown(); 3000];
        let timed: Timed<Move> = schedule.into_iter().collect();
        let mut runner = Runner::new(Truth);
        let ((), taken) = allocations(|| runner.run_timed(&mut toy, &timed, &mut shown));
        prop_assert_eq!(taken, 0);
    }
}
