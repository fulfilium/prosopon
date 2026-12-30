//! A term of the Prodrome is a circuit, and it stands in one module with the thing that it judges.

#[path = "../../../circuits/tests/engine/mod.rs"]
mod engine;
mod fold;
mod pole;

use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::FRAC_PI_2;

use circuits::numbers::Circuit;
use circuits::wasm::Compiled;
use circuits::{On, named};
use clocked::Runner;
use fold::{EVENT, Judgment, TODO, TOLD, Told, micros};
use prodrome::breaks::breakpoints;
use prodrome::fpl::{
    Delta, Env, Instant, Outcome, fulfillment, mk_absent, mk_after, mk_conj, mk_curve, mk_decay,
    mk_flat, mk_gate, mk_importance, mk_least, mk_mean, mk_offset, mk_offset_by, mk_periodic,
    mk_piecewise, mk_recur, mk_ref, mk_shift, mk_within,
};
use prodrome::term::{CurvePoint, KernelF, Member, Term};
use proptest::prelude::*;
use prosopon_balancingpole::world::{Body, Cart, Motor, Pole, RAIL, Touch, Truth};

/// A value at a port, as a module has it in memory.
#[derive(Clone, Copy, Debug)]
enum Cell {
    Number(f64),
    Truth(bool),
}

impl Cell {
    fn bytes(self) -> Vec<u8> {
        match self {
            Self::Number(x) => x.to_le_bytes().to_vec(),
            Self::Truth(x) => u32::from(x).to_le_bytes().to_vec(),
        }
    }
}

/// What the module gives at each of these ticks is, bit for bit, what the run gave, also where another instance goes on
/// from the state of the first.
fn module_gives(compiled: &Compiled, ticks: &[(Vec<Cell>, Vec<Cell>)]) {
    let [clock] = &compiled.clocks[..] else {
        panic!("a circuit on one clock");
    };
    let mut inputs = vec![0; clock.inputs.size * ticks.len()];
    for (record, (given, _)) in inputs.chunks_mut(clock.inputs.size).zip(ticks) {
        assert_eq!(clock.inputs.rows.len(), given.len());
        for ((_, at, _), cell) in clock.inputs.rows.iter().zip(given) {
            let bytes = cell.bytes();
            record[*at..][..bytes.len()].copy_from_slice(&bytes);
        }
    }
    let before = ticks.len() / 2;
    let (first, rest) = inputs.split_at(clock.inputs.size * before);
    let mut plays = engine::Plays::new(compiled);
    let mut outputs = plays.block(0, first, before);
    outputs.extend(plays.moved().block(0, rest, ticks.len() - before));
    for (record, (given, gave)) in outputs.chunks(clock.outputs.size).zip(ticks) {
        assert_eq!(clock.outputs.rows.len(), gave.len());
        for ((_, at, _), cell) in clock.outputs.rows.iter().zip(gave) {
            let bytes = cell.bytes();
            assert_eq!(record[*at..][..bytes.len()], bytes, "{cell:?} of {given:?}");
        }
    }
}

/// What a circuit is told, as the Prodrome has it.
#[derive(Clone, Copy, Debug)]
struct Known {
    done: Option<Instant>,
    cancelled: Option<Instant>,
    upright: Option<f64>,
    centred: Option<f64>,
}

impl Known {
    fn env(self, tended: &BTreeSet<Instant>) -> Env {
        let done = self.done.map(Outcome::Completed);
        let outcomes: BTreeSet<_> = done
            .into_iter()
            .chain(self.cancelled.map(Outcome::Cancelled))
            .map(Some)
            .collect();
        let named = |name: &str| name.to_owned();
        Env {
            outcomes: (!outcomes.is_empty())
                .then(|| (named(EVENT), outcomes))
                .into_iter()
                .collect(),
            tended: BTreeMap::from([(named(TODO), tended.clone())]),
        }
    }

    fn told(self, tended: Option<Instant>) -> Told {
        let time = |at: Option<Instant>| maybe(at.map(micros));
        (
            time(self.done),
            time(self.cancelled),
            time(tended),
            maybe(self.upright),
            maybe(self.centred),
        )
    }
}

fn maybe(value: Option<f64>) -> (f64, bool) {
    (value.unwrap_or(0.0), value.is_some())
}

fn cells(told: Told) -> Vec<Cell> {
    let (done, cancelled, tended, upright, centred) = told;
    [done, cancelled, tended, upright, centred]
        .into_iter()
        .flat_map(|(x, has)| [Cell::Number(x), Cell::Truth(has)])
        .collect()
}

/// The furthest that the circuits of these terms are from `fulfillment` where a term takes a power, a logarithm or an
/// exponential. There the language has its own and Rust has those of the machine. Everywhere else the numbers are equal.
const NEAR: f64 = 1e-12;

/// The circuit of `term` gives, at each of `times`, what `fulfillment` gives.
fn same(term: &Term, known: Known, tended: &BTreeSet<Instant>, times: &[Instant]) {
    let judgment = Judgment::of(term).expect("it names what the circuit is told");
    let names = (("t", TOLD), ("out", "has"));
    let circuit =
        Circuit::<On<Truth, (f64, Told), (f64, bool)>>::new("judged", names, |p, (t, told)| {
            judgment.at(p, t, told)
        });
    let closed = judgment.closed(known.upright, known.centred);
    let powers = closed.any(|layer| {
        matches!(
            layer,
            KernelF::Conj { .. }
                | KernelF::Mean { .. }
                | KernelF::Within { .. }
                | KernelF::Importance { .. }
        )
    });
    let bound = if powers { NEAR } else { 0.0 };
    let (mut truth, mut run, env) = (Runner::new(Truth), circuit.start(), known.env(tended));
    let ticks: Vec<_> = times
        .iter()
        .map(|&at| {
            let told = known.told(tended.range(..=at).next_back().or(tended.first()).copied());
            let (x, has) = run.step(truth.tick(), (micros(at), told));
            let is = fulfillment(&closed, at, &env);
            assert_eq!(has, is.is_some(), "whether there is a value at {at}");
            if let Some(is) = is {
                assert!((x - is).abs() <= bound, "{x} is not {is} at {at}");
            }
            let given = [vec![Cell::Number(micros(at))], cells(told)].concat();
            (given, vec![Cell::Number(x), Cell::Truth(has)])
        })
        .collect();
    module_gives(&circuit.compile(), &ticks);
}

/// An hour of a few days, so that a time often is a landmark of a term.
fn hour() -> impl Strategy<Value = Instant> {
    let first = first_day();
    (0..96_i64).prop_map(move |n| first + Delta::hours(n))
}

fn first_day() -> Instant {
    chrono::NaiveDate::from_ymd_opt(2026, 3, 1)
        .and_then(|day| day.and_hms_opt(0, 0, 0))
        .expect("a day")
}

fn long() -> impl Strategy<Value = Delta> {
    (1..40_i64).prop_map(Delta::hours)
}

fn power() -> impl Strategy<Value = f64> {
    prop_oneof![Just(0.0), Just(1.0), 0.0625..32.0, -32.0..-0.0625]
}

fn below_zero() -> impl Strategy<Value = f64> {
    prop_oneof![Just(0.0), Just(-1.0), -32.0..-0.0625]
}

fn share() -> impl Strategy<Value = f64> {
    prop_oneof![Just(0.0), Just(1.0), 0.0..=1.0]
}

fn leaf() -> impl Strategy<Value = Term> {
    let point = || (hour(), share());
    prop_oneof![
        share().prop_map(|x| mk_flat(x).unwrap()),
        Just(mk_absent()),
        prop::sample::select(vec![TOLD.3.0, TOLD.4.0])
            .prop_map(|name| mk_ref(name.into()).unwrap()),
        (
            0.0..=0.98,
            share(),
            hour(),
            long(),
            prop::option::of(hour())
        )
            .prop_filter_map("a decay", |(start, end, due, lead, from)| {
                mk_decay(start, end, due, lead, from).ok()
            }),
        prop::collection::btree_map(hour(), share(), 1..5).prop_map(|points| {
            let points = points.into_iter().map(|(at, value)| CurvePoint {
                at,
                value,
                label: String::new(),
            });
            mk_curve(points.collect()).unwrap()
        }),
        point().prop_map(|(at, x)| {
            mk_piecewise(mk_absent(), vec![(at, mk_flat(x).unwrap())]).unwrap()
        }),
    ]
}

/// What a random term may have in it, beside what it always may.
#[derive(Clone, Copy)]
struct Has {
    powers: bool,
    recur: bool,
}

/// The terms over these, one layer more.
fn over(inner: &BoxedStrategy<Term>, has: Has) -> BoxedStrategy<Term> {
    let one = || inner.clone();
    let powers = prop_oneof![
        (prop::collection::vec(one(), 0..4), below_zero())
            .prop_map(|(terms, p)| mk_conj(terms, p).unwrap()),
        (prop::collection::vec((0.1..5.0, one()), 1..4), below_zero()).prop_map(|(members, p)| {
            let members = members.into_iter();
            let members = members.map(|(weight, term)| Member { weight, term });
            mk_mean(members.collect(), p).unwrap()
        }),
        (0.25..8.0, one()).prop_map(|(w, term)| mk_importance(w, term).unwrap()),
    ];
    let recur = (hour(), one(), one())
        .prop_map(|(at, term, pending)| mk_recur(TODO.into(), at, term, pending).unwrap());
    let always = prop_oneof![
        prop::collection::vec(one(), 1..4).prop_map(|terms| mk_least(terms).unwrap()),
        (-1.0..=1.0, one()).prop_map(|(by, term)| mk_offset(by, term).unwrap()),
        (one(), one()).prop_map(|(by, term)| mk_offset_by(by, term).unwrap()),
        (one(), one()).prop_map(|(gate, body)| mk_gate(gate, body).unwrap()),
        (-40..40_i64, one()).prop_map(|(by, term)| mk_shift(Delta::hours(by), term).unwrap()),
        (long(), hour(), one())
            .prop_map(|(period, from, term)| mk_periodic(period, from, term).unwrap()),
        (one(), prop::collection::btree_map(hour(), one(), 1..3))
            .prop_map(|(head, pieces)| mk_piecewise(head, pieces.into_iter().collect()).unwrap()),
        (hour(), one(), one()).prop_map(|(at, term, pending)| {
            mk_after(EVENT.into(), at, term, pending, None).unwrap()
        }),
    ];
    prop_oneof![
        8 => always,
        if has.powers { 4 } else { 0 } => powers,
        u32::from(has.recur) => recur,
    ]
    .boxed()
}

/// Terms of up to so many layers over a leaf.
fn terms(layers: usize, has: Has) -> BoxedStrategy<Term> {
    (0..layers).fold(leaf().boxed(), |inner, _| {
        prop_oneof![1 => leaf(), 3 => over(&inner, has)].boxed()
    })
}

/// A window over a term that takes no powers, because an engine refuses a module that is too large.
fn window() -> impl Strategy<Value = Term> {
    let inner = terms(
        1,
        Has {
            powers: false,
            recur: true,
        },
    );
    (long(), power(), inner).prop_map(|(window, p, term)| mk_within(window, p, term).unwrap())
}

/// A layer with this term in it once.
fn around(term: impl Strategy<Value = Term>) -> impl Strategy<Value = Term> {
    (term, leaf(), hour(), -40..40_i64, 0..5).prop_map(|(term, leaf, at, by, layer)| match layer {
        0 => mk_shift(Delta::hours(by), term).unwrap(),
        1 => mk_gate(leaf, term).unwrap(),
        2 => mk_conj(vec![leaf, term], -1.0).unwrap(),
        3 => mk_after(EVENT.into(), at, term, leaf, None).unwrap(),
        _ => mk_recur(TODO.into(), at, leaf, term).unwrap(),
    })
}

fn known() -> impl Strategy<Value = Known> {
    let time = || prop::option::of(hour());
    let value = || prop::option::of(share());
    (time(), time(), value(), value()).prop_map(|(done, cancelled, upright, centred)| Known {
        done,
        cancelled,
        upright,
        centred,
    })
}

/// A time before, at or after an hour, a landmark of the term, or a time at which something happened.
fn times(
    term: &Term,
    chosen: Vec<(prop::sample::Index, bool, Instant, i64)>,
    known: Known,
    tended: &BTreeSet<Instant>,
) -> Vec<Instant> {
    let judgment = Judgment::of(term).expect("it names what the circuit is told");
    let breaks = breakpoints(&judgment.closed(known.upright, known.centred));
    let happened = known.done.into_iter().chain(known.cancelled);
    let happened = happened.chain(tended.iter().copied()).collect();
    let marks = [breaks.slopes, breaks.jumps, happened].concat();
    let time = |(which, landmark, hour, by): (prop::sample::Index, bool, _, _)| {
        let at = if landmark && !marks.is_empty() {
            *which.get(&marks)
        } else {
            hour
        };
        at + Delta::microseconds(by)
    };
    chosen.into_iter().map(time).collect()
}

fn chosen() -> impl Strategy<Value = Vec<(prop::sample::Index, bool, Instant, i64)>> {
    prop::collection::vec(
        (
            any::<prop::sample::Index>(),
            any::<bool>(),
            hour(),
            -1..=1_i64,
        ),
        8,
    )
}

const NEVER: Has = Has {
    powers: true,
    recur: false,
};

proptest! {
    #[test]
    fn a_circuit_gives_the_fulfillment_of_its_term(
        term in terms(3, Has { powers: true, recur: true }),
        known in known(),
        tended in prop::option::of(hour()),
        chosen in chosen(),
    ) {
        let tended = tended.into_iter().collect();
        same(&term, known, &tended, &times(&term, chosen, known, &tended));
    }

    #[test]
    fn a_circuit_gives_the_fulfillment_of_a_window(
        term in around(window()),
        known in known(),
        tended in prop::option::of(hour()),
        chosen in chosen(),
    ) {
        let tended = tended.into_iter().collect();
        same(&term, known, &tended, &times(&term, chosen, known, &tended));
    }

    #[test]
    fn what_recurs_is_told_when_it_was_last_tended(
        (anchor, term, pending) in (hour(), terms(2, NEVER), terms(1, NEVER)),
        known in known(),
        tended in prop::collection::btree_set(hour(), 2..6),
        chosen in chosen(),
    ) {
        let term = mk_recur(TODO.into(), anchor, term, pending).unwrap();
        same(&term, known, &tended, &times(&term, chosen, known, &tended));
    }
}

/// That the pole stands, above all, and that the cart is not at an end of the rail. It is lenient for the first second.
fn good() -> Judgment {
    let start = first_day();
    let lenient = [(0, 0.3), (1, 0.0)].map(|(seconds, value)| CurvePoint {
        at: start + Delta::seconds(seconds),
        value,
        label: String::new(),
    });
    let named = |name: &str| mk_ref(name.into()).unwrap();
    let members = [
        (3.0, named(TOLD.3.0)),
        (1.0, mk_offset(0.5, named(TOLD.4.0)).unwrap()),
    ];
    let members = members.map(|(weight, term)| Member { weight, term });
    let mean = mk_mean(members.to_vec(), -2.0).unwrap();
    let term = mk_offset_by(mk_curve(lenient.to_vec()).unwrap(), mean).unwrap();
    Judgment::of(&term).expect("it names what the circuit is told")
}

/// The push and the time, to where the cart is, how far the pole leans, the two things that are judged, and the judgment.
type Judged = On<Truth, (f64, f64), ((f64, f64), (f64, f64), (f64, bool))>;

fn judged(from: Body, judgment: &Judgment) -> Circuit<Judged> {
    let names = (
        ("newtons", "now"),
        (
            ("place", "lean"),
            ("upright", "centred"),
            ("good", "judged"),
        ),
    );
    Circuit::new("judged", names, |p, (newtons, now)| {
        let (place, lean) = pole::pole(p, from, newtons, 0.001);
        named! {
            let upright = 1.0 - pole::size(lean) / FRAC_PI_2;
            let centred = 1.0 - pole::size(place) / RAIL;
        }
        let never = (p.always(0.0), p.always(false));
        let known = |x| (x, p.always(true));
        let good = judgment.at(
            p,
            now,
            (never, never, never, known(upright), known(centred)),
        );
        ((place, lean), (upright, centred), good)
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    #[test]
    fn a_pole_and_its_judgment_are_one_circuit(
        place in -1.0..1.0,
        lean in -0.3..0.3,
        pushes in prop::collection::vec(-15.0..15.0, 1..30),
    ) {
        let from = Body { cart: Cart { place, speed: 0.0 }, pole: Pole { lean, spin: 0.0 } };
        let (judgment, start) = (good(), first_day());
        let circuit = judged(from, &judgment);
        let (mut truth, mut run, mut body) = (Runner::new(Truth), circuit.start(), from);
        let mut now = start;
        let mut ticks = vec![];
        for newtons in pushes.into_iter().flat_map(|push| [push; 100]) {
            let ((place, lean), (upright, centred), (good, judged)) =
                run.step(truth.tick(), (newtons, micros(now)));
            body = body.after(Motor::Push(newtons), Touch::NONE, 0.001);
            prop_assert!((body.cart.place - place).abs() < 1e-9 && (body.pole.lean - lean).abs() < 1e-9);
            let is = fulfillment(&judgment.closed(Some(upright), Some(centred)), now, &Env::new());
            prop_assert!(judged && is.is_some_and(|is| (is - good).abs() <= NEAR));
            let numbers = [place, lean, upright, centred, good].map(Cell::Number);
            ticks.push((
                vec![Cell::Number(newtons), Cell::Number(micros(now))],
                [&numbers[..], &[Cell::Truth(judged)]].concat(),
            ));
            now += Delta::milliseconds(1);
        }
        module_gives(&circuit.compile(), &ticks);
    }
}

#[test]
fn the_equations_of_the_judged_pole_are_those_of_the_note() {
    let note = include_str!("../../../../docs/circuit-language.md");
    let equations = note
        .split("```text\n")
        .find(|text| text.starts_with("judged("))
        .and_then(|text| text.split("```").next());
    let text = judged(Body::default(), &good()).to_string();
    let own = text.split_inclusive('\n').take_while(|line| *line != "\n");
    assert_eq!(equations, Some(own.collect::<String>().as_str()));
}
