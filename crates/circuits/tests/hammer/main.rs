//! The hammer of `docs/circuit-language.md` §6, written with signals, gives the samples of the one in Rust, bit for bit.

mod rust;

use circuits::{Circuit, On, Sheet, Signal, choose, delay};
use clocked::{Clock, Runner};
use sha2::{Digest, Sha256};

struct Sound;
impl Clock for Sound {}

type Wide<'p> = Signal<'p, Sound, f64>;
type Bank<'p> = Signal<'p, Sound, f32, 8>;

const LN_2: f64 = std::f64::consts::LN_2;

fn exp(x: Wide<'_>) -> Wide<'_> {
    let whole = (x / LN_2 + 0.5).floor().named("whole");
    let r = (x - whole * LN_2).named("r");
    let series = (1..=12)
        .rev()
        .fold(1.0 + 1.0 * r / 13.0, |y, n| 1.0 + y * r / f64::from(n));
    series.named("series").scale(whole)
}

fn ln(x: Wide<'_>) -> Wide<'_> {
    let near = x.scale(0.0 - x.exponent()).named("near");
    let above = near.above(std::f64::consts::SQRT_2).named("above");
    let m = choose(above, near / 2.0, near).named("m");
    let whole = choose(above, x.exponent() + 1.0, x.exponent());
    let part = ((m - 1.0) / (m + 1.0)).named("part");
    let q = (part * part).named("q");
    let series = (0..11).rev().fold(0.0 * q + 1.0 / 23.0, |y, n| {
        y * q + 1.0 / f64::from(2 * n + 1)
    });
    whole * LN_2 + 2.0 * part * series.named("series")
}

fn power<'p>(x: Wide<'p>, y: Wide<'p>) -> Wide<'p> {
    exp((y * ln(x)).named("x"))
}

fn positive(x: Wide<'_>) -> Wide<'_> {
    choose(x.above(0.0), x, 0.0)
}

/// What a hammer is made of, `give` of the string that it touches, and how long a tick is.
#[derive(Clone, Copy)]
struct Felt<'p> {
    mass: Wide<'p>,
    root: Wide<'p>,
    half: Wide<'p>,
    give: Wide<'p>,
    second: Wide<'p>,
}

fn hammer<'p>(p: Sheet<'p>, felt: Felt<'p>, strike: Wide<'p>, string: Wide<'p>) -> Wide<'p> {
    let Felt {
        mass,
        root,
        half,
        give,
        second,
    } = felt;
    let struck = strike.above(0.0).named("struck");
    p.feedback(
        (delay(false), delay(0.0), delay(0.0), delay(0.0)),
        |(flew, left, pressed, winding)| {
            let flies = choose(struck, true, flew).named("flies");
            let speed = (choose(struck, strike, left) - 9.81 * second).named("speed");
            let deep = choose(struck, 0.0, pressed).named("deep");
            let wound = choose(struck, 0.0, winding).named("wound");
            let closing = (speed - string).named("closing");
            let moved = (1.0 / mass + give).named("moved");
            let middle = (deep + 0.5 * second * closing).named("middle");
            let touches = middle.above(0.0).named("touches");
            let stiff = choose(touches, root * power(middle, half), 0.0).named("stiff");
            let slope = (0.5 * stiff * stiff * second + 0.15 * stiff * wound).named("slope");
            let force = ((stiff * wound + slope * closing) / (1.0 + 0.5 * moved * second * slope))
                .named("force");
            let push = choose(force.above(0.0), force * second, 0.0).named("push");
            let mean = (closing - 0.5 * moved * push).named("mean");
            let winding = choose(
                flies,
                choose(
                    touches,
                    positive((wound + stiff * second * mean).named("wind")),
                    0.0,
                ),
                0.0,
            );
            let pressed = choose(flies, deep + second * mean, 0.0).named("pressed");
            let left = choose(flies, speed - push / mass, 0.0).named("left");
            let flew = choose(flies, pressed.above(-0.002), false);
            (
                (flew, left, pressed, winding.named("winding")),
                choose(flies, push, 0.0),
            )
        },
    )
}

fn key<'p>(
    p: Sheet<'p>,
    [cos, sin, touch]: [Bank<'p>; 3],
    felt: Felt<'p>,
    strike: Wide<'p>,
) -> Signal<'p, Sound, f32> {
    p.feedback((delay(0.0), delay(0.0), delay(0.0_f32)), |(v, s, out)| {
        let v = v.named("v");
        let hit = (s - (0.001 * out).each()).named("hit");
        let turn = (v * cos - hit * sin).named("turn");
        let s = (v * sin + hit * cos).named("s");
        let blow = hammer(p, felt, strike, (touch * turn).sum().wide()).named("blow");
        let out = s.sum();
        ((turn + touch * blow.narrow().each(), s, out), out)
    })
}

type Wides = (f64, f64, f64, f64, f64);
type Key = On<Sound, ([f32; 8], [f32; 8], [f32; 8], Wides, f64), f32>;

fn circuit() -> Circuit<Key> {
    let felt = ("mass", "root", "half", "give", "second");
    Circuit::new(
        "key",
        (("cos", "sin", "touch", felt, "strike"), "out"),
        |p, (cos, sin, touch, (mass, root, half, give, second), strike)| {
            key(
                p,
                [cos, sin, touch],
                Felt {
                    mass,
                    root,
                    half,
                    give,
                    second,
                },
                strike,
            )
        },
    )
}

#[test]
fn the_hammer_of_the_note_gives_the_samples_of_the_rust() {
    let circuit = circuit();
    let [cos, sin, touch] =
        [rust::COS, rust::SIN, rust::TOUCH].map(|bank| bank.map(f32::from_bits));
    let [mass, root, half, give] = rust::FELT.map(f64::from_bits);
    let felt = (mass, root, half, give, f64::from_bits(rust::SECOND));

    let (mut sound, mut run) = (Runner::new(Sound), circuit.start());
    let heard: Vec<u32> = (0..rust::SAMPLES)
        .map(|t| {
            let strike = rust::STRIKES
                .iter()
                .find(|(at, _)| *at == t)
                .map_or(0.0, |(_, speed)| f64::from(*speed));
            run.step(sound.tick(), (cos, sin, touch, felt, strike))
                .to_bits()
        })
        .collect();

    let first = rust::STRIKES[0].0;
    assert_eq!(heard[first..][..rust::CONTACT.len()], rust::CONTACT);
    let bytes: Vec<u8> = heard
        .iter()
        .flat_map(|sample| sample.to_le_bytes())
        .collect();
    assert_eq!(Sha256::digest(bytes)[..], rust::DIGEST);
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
