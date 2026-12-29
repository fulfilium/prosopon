//! The hammer of `docs/circuit-language.md` §6, written with signals, gives the samples of the one in Rust, bit for bit.

#[path = "../engine/mod.rs"]
mod engine;
mod rust;

use circuits::numbers::{Circuit, Sheet, Signal};
use circuits::{Compiled, On, Same, choose, define, delay, named};
use clocked::wiring::Delay;
use clocked::{Clock, Runner};
use sha2::{Digest, Sha256};

struct Sound;
impl Clock for Sound {}

type Wide<'p> = Signal<'p, Sound, f64>;
type Bank<'p> = Signal<'p, Sound, f32, 8>;

const LN_2: f64 = std::f64::consts::LN_2;

/// The exponential by the first `terms` terms of its series after the 1.
fn series(x: Wide<'_>, terms: u8) -> Wide<'_> {
    named! {
        let whole = (x / LN_2 + 0.5).floor();
        let r = x - whole * LN_2;
        let series = (1..terms)
            .rev()
            .fold(1.0 + 1.0 * r / f64::from(terms), |y, n| 1.0 + y * r / f64::from(n));
    }
    series.scale(whole)
}

fn exp(x: Wide<'_>) -> Wide<'_> {
    define("exp", ("x", "out"), x, |_, x| series(x, 13))
}

fn ln(x: Wide<'_>) -> Wide<'_> {
    define("ln", ("x", "out"), x, |_, x| {
        named! {
            let near = x.scale(0.0 - x.exponent());
            let above = near.above(std::f64::consts::SQRT_2);
            let m = choose(above, near / 2.0, near);
            let part = (m - 1.0) / (m + 1.0);
            let q = part * part;
            let series = (0..11)
                .rev()
                .fold(0.0 * q + 1.0 / 23.0, |y, n| y * q + 1.0 / f64::from(2 * n + 1));
            let whole = choose(above, x.exponent() + 1.0, x.exponent());
        }
        whole * LN_2 + 2.0 * part * series
    })
}

fn power<'p>(x: Wide<'p>, y: Wide<'p>) -> Wide<'p> {
    define("power", (("x", "y"), "out"), (x, y), |_, (x, y)| {
        exp(y * ln(x))
    })
}

fn positive(x: Wide<'_>) -> Wide<'_> {
    choose(x.above(0.0), x, 0.0)
}

/// What a hammer is made of, `give` of the string that it touches, and how long a tick is.
type Felt<S> = (S, S, S, S, S);
const FELT: Felt<&str> = ("mass", "root", "half", "give", "second");

fn hammer<'p>(felt: Felt<Wide<'p>>, strike: Wide<'p>, string: Wide<'p>) -> Wide<'p> {
    let names = ((FELT, "strike", "string"), "out");
    define("hammer", names, (felt, strike, string), |p, inputs| {
        let ((mass, root, half, give, second), strike, string) = inputs;
        named! {
            let struck = strike.above(0.0);
        }
        p.feedback(
            (delay(false), delay(0.0), delay(0.0), delay(0.0)),
            |(flew, left, pressed, winding)| {
                named! {
                    let flies = choose(struck, true, flew);
                    let speed = choose(struck, strike, left) - 9.81 * second;
                    let deep = choose(struck, 0.0, pressed);
                    let wound = choose(struck, 0.0, winding);
                    let closing = speed - string;
                    let moved = 1.0 / mass + give;
                    let middle = deep + 0.5 * second * closing;
                    let touches = middle.above(0.0);
                    let stiff = choose(touches, root * power(middle, half), 0.0);
                    let slope = 0.5 * stiff * stiff * second + 0.15 * stiff * wound;
                    let force = (stiff * wound + slope * closing) / (1.0 + 0.5 * moved * second * slope);
                    let push = choose(force.above(0.0), force * second, 0.0);
                    let mean = closing - 0.5 * moved * push;
                    let wind = wound + stiff * second * mean;
                    let winding = choose(flies, choose(touches, positive(wind), 0.0), 0.0);
                    let pressed = choose(flies, deep + second * mean, 0.0);
                }
                let left = choose(flies, speed - push / mass, 0.0);
                let flew = choose(flies, pressed.above(-0.002), false);
                ((flew, left, pressed, winding), choose(flies, push, 0.0))
            },
        )
    })
}

fn key<'p>(
    p: Sheet<'p>,
    [cos, sin, touch]: [Bank<'p>; 3],
    felt: Felt<Wide<'p>>,
    strike: Wide<'p>,
) -> Signal<'p, Sound, f32> {
    p.feedback((delay(0.0), delay(0.0), delay(0.0_f32)), |(v, s, out)| {
        let v = v.named("v");
        named! {
            let hit = s - (0.001 * out).each();
            let turn = v * cos - hit * sin;
            let s = v * sin + hit * cos;
            let string = (touch * turn).sum().wide();
            let blow = hammer(felt, strike, string);
        }
        let out = s.sum();
        ((turn + touch * blow.narrow().each(), s, out), out)
    })
}

type Given = ([f32; 8], [f32; 8], [f32; 8], Felt<f64>, f64);
type Key = On<Sound, Given, f32>;

fn circuit() -> Circuit<Key> {
    Circuit::new(
        "key",
        (("cos", "sin", "touch", FELT, "strike"), "out"),
        |p, (cos, sin, touch, felt, strike)| key(p, [cos, sin, touch], felt, strike),
    )
}

/// The records of the key for what [`given`] gives, as a circuit's module takes them.
fn records(ticks: std::ops::Range<usize>) -> Vec<u8> {
    let record = |t| {
        let (cos, sin, touch, (mass, root, half, give, second), strike) = given(t);
        let banks = [cos, sin, touch].concat();
        let numbers = [mass, root, half, give, second, strike];
        let mut record: Vec<_> = banks.iter().flat_map(|x| x.to_le_bytes()).collect();
        record.extend(numbers.iter().flat_map(|x| x.to_le_bytes()));
        record
    };
    ticks.flat_map(record).collect()
}

/// What goes into the key at the sample `t` of the fixture.
fn given(t: usize) -> Given {
    let [cos, sin, touch] =
        [rust::COS, rust::SIN, rust::TOUCH].map(|bank| bank.map(f32::from_bits));
    let [mass, root, half, give] = rust::FELT.map(f64::from_bits);
    let felt = (mass, root, half, give, f64::from_bits(rust::SECOND));
    let strike = rust::STRIKES
        .iter()
        .find(|(at, _)| *at == t)
        .map_or(0.0, |(_, speed)| f64::from(*speed));
    (cos, sin, touch, felt, strike)
}

fn is_what_the_rust_gave(heard: &[u32]) {
    let first = rust::STRIKES[0].0;
    assert_eq!(heard[first..][..rust::CONTACT.len()], rust::CONTACT);
    let bytes: Vec<u8> = heard
        .iter()
        .flat_map(|sample| sample.to_le_bytes())
        .collect();
    assert_eq!(Sha256::digest(bytes)[..], rust::DIGEST);
}

#[test]
fn the_hammer_of_the_note_gives_the_samples_of_the_rust() {
    let (circuit, mut sound) = (circuit(), Runner::new(Sound));
    let mut run = circuit.start();
    let heard: Vec<u32> = (0..rust::SAMPLES)
        .map(|t| run.step(sound.tick(), given(t)).to_bits())
        .collect();
    is_what_the_rust_gave(&heard);
}

#[test]
fn the_compiled_hammer_gives_the_samples_of_the_rust() {
    const BLOCK: usize = 128;
    /// The hammer has been on the string since the sample 3,040.
    const MOVES: usize = 24 * BLOCK;
    let compiled = circuit().compile();
    let mut plays = engine::Plays::new(&compiled);
    let mut heard = vec![];
    for t in (0..rust::SAMPLES).step_by(BLOCK) {
        if t == MOVES {
            let mut fresh = engine::Plays::new(&compiled);
            fresh.state().copy_from_slice(plays.state());
            plays = fresh;
        }
        heard.extend(plays.block(0, &records(t..t + BLOCK), BLOCK));
    }
    let samples = heard.chunks(4);
    let samples = samples.map(|sample| u32::from_le_bytes(sample.try_into().expect("four bytes")));
    is_what_the_rust_gave(&samples.collect::<Vec<_>>());
    // What the key costs: the bytes of its state, and those of its module.
    assert_eq!((compiled.state.len(), compiled.bytes.len()), (96, 3_289));
}

#[test]
fn the_text_of_the_key_is_the_equations_of_the_note() {
    let note = include_str!("../../../../docs/circuit-language.md");
    let text = note
        .split("```text\n")
        .find(|text| text.starts_with("key("))
        .and_then(|text| text.split("```").next());
    assert_eq!(text, Some(circuit().to_string().as_str()));
}

#[test]
fn the_delays_and_the_work_of_the_key_are_those_of_the_note() {
    let circuit = circuit();
    for (out, _) in circuit.outputs() {
        for (input, name) in circuit.inputs() {
            let ticks = match name {
                "cos" | "sin" => 0,
                _ => 1,
            };
            assert_eq!(circuit.delay(input, out), Delay::After(ticks), "{name}");
        }
    }
    assert_eq!(circuit.work::<Sound, _>(), 237);
}

/// The key and a count of the ticks, which hears nothing of the key.
type Beside = On<Sound, Given, (f32, f64)>;

#[test]
fn a_shorter_series_is_heard_in_the_key_and_leaves_what_is_beside_it() {
    let exp = |terms| {
        Circuit::<On<Sound, f64, f64>>::new("exp", ("x", "out"), move |_, x| series(x, terms))
    };
    let old = Circuit::<Beside>::new(
        "beside",
        (("cos", "sin", "touch", FELT, "strike"), ("out", "ticks")),
        |p, (cos, sin, touch, felt, strike)| {
            let ticks = p.feedback(delay(0.0), |ticks| (ticks + 1.0, ticks));
            (key(p, [cos, sin, touch], felt, strike), ticks)
        },
    );
    let new = old.replace(&exp(13), &exp(3));

    let (mut sound, mut before, mut after) = (Runner::new(Sound), old.start(), new.start());
    let first = rust::STRIKES[0].0;
    let mut heard = false;
    for t in 0..first + rust::CONTACT.len() {
        let now = sound.tick();
        let ((out, ticks), (out_new, ticks_new)) =
            (before.step(now, given(t)), after.step(now, given(t)));
        heard |= out.to_bits() != out_new.to_bits();
        assert_eq!(ticks.to_bits(), ticks_new.to_bits());
    }
    assert!(heard, "the call of the definition is changed");

    let Same { old, new, layers } = old.same(&new);
    let outputs =
        |circuit: &Circuit<Beside>| -> Vec<_> { circuit.outputs().map(|(id, _)| id).collect() };
    let kept: Vec<_> = outputs(&new)
        .iter()
        .map(|id| layers.get(id).copied())
        .collect();
    assert_eq!(kept, [None, Some(outputs(&old)[1])]);
}
