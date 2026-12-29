//! The operations on numbers in WebAssembly. Each gives the same bits there as in Rust, but for those of a NaN.

use super::operations::{Arithmetic, Compared, Comparison, Narrow, Numeric, Over, Sign, Wide};
use crate::layer::At;
use crate::wasm::bytes as w;
use crate::wasm::{Both, Code, Coded, Held, Instruction, Lane, Width};

/// The instructions that there are for both widths of number. Their numbers here and
/// below are those of the WebAssembly specification, "Binary Format".
struct Instructions {
    add: Both,
    subtract: Both,
    multiply: Both,
    divide: Both,
    root: Both,
    below: Both,
    above: Both,
}

const F32: Instructions = Instructions {
    add: Both::new(0x92, 0xe4),
    subtract: Both::new(0x93, 0xe5),
    multiply: Both::new(0x94, 0xe6),
    divide: Both::new(0x95, 0xe7),
    root: Both::new(0x91, 0xe3),
    below: Both::new(0x5d, 0x43),
    above: Both::new(0x5e, 0x44),
};
const F64: Instructions = Instructions {
    add: Both::new(0xa0, 0xf0),
    subtract: Both::new(0xa1, 0xf1),
    multiply: Both::new(0xa2, 0xf2),
    divide: Both::new(0xa3, 0xf3),
    root: Both::new(0x9f, 0xef),
    below: Both::new(0x63, 0x49),
    above: Both::new(0x64, 0x4a),
};
const F64_ABSOLUTE: Both = Both::new(0x99, 0xec);
const F64_FLOOR: Both = Both::new(0x9c, 0x75);
const F64_LEAST: Both = Both::new(0xa4, 0xf4);
const F64_MOST: Both = Both::new(0xa5, 0xf5);
const F64_DIFFERS: Both = Both::new(0x62, 0x48);
const F64_AT_MOST: Both = Both::new(0x65, 0x4b);

const I64_AND: Instruction = Instruction::Plain(0x83);
const I64_ADD: Instruction = Instruction::Plain(0x7c);
const I64_LEFT: Instruction = Instruction::Plain(0x86);
const I64_RIGHT: Instruction = Instruction::Plain(0x88);
const F32_OF_F64: Instruction = Instruction::Plain(0xb6);
const F64_OF_F32: Instruction = Instruction::Plain(0xbb);
const F64_OF_I64: Instruction = Instruction::Plain(0xb9);
const I64_OF_F64: Instruction = Instruction::Saturating(6);
const BITS_OF_F64: Instruction = Instruction::Plain(0xbd);
const F64_OF_BITS: Instruction = Instruction::Plain(0xbf);

const V128_AND: Instruction = Instruction::Vector(0x4e);
const F32X4_OF_F64X2: Instruction = Instruction::Vector(0x5e);
const F64X2_OF_F32X4: Instruction = Instruction::Vector(0x5f);
const I64X2_ALL: Instruction = Instruction::Vector(0xc3);
const I64X2_LEFT: Instruction = Instruction::Vector(0xcb);
const I64X2_RIGHT: Instruction = Instruction::Vector(0xcd);
const I64X2_ADD: Instruction = Instruction::Vector(0xce);
const I32X4_OF_F64X2: Instruction = Instruction::Vector(0xfc);
const F64X2_OF_I32X4: Instruction = Instruction::Vector(0xfe);

impl Held for f32 {
    const LANE: Lane = Lane::F32;

    fn bytes(&self) -> Vec<u8> {
        self.to_le_bytes().to_vec()
    }
}

impl Held for f64 {
    const LANE: Lane = Lane::F64;

    fn bytes(&self) -> Vec<u8> {
        self.to_le_bytes().to_vec()
    }
}

fn arithmetic<K: Numeric + Held>(of: &Over<K>, is: &Instructions, code: &mut Code<'_>) {
    match *of {
        Arithmetic::Of(sign, x, y) => {
            code.at(x);
            code.at(y);
            code.both(match sign {
                Sign::Add => is.add,
                Sign::Subtract => is.subtract,
                Sign::Multiply => is.multiply,
                Sign::Divide => is.divide,
            });
        }
        Arithmetic::Root(x) => {
            code.at(x);
            code.both(is.root);
        }
        Arithmetic::Sum(x) => match code.places(x) {
            0 => code.constant(&K::NOTHING),
            1 => code.nth(x, 0),
            places => sum(x, places, is, code),
        },
    }
}

/// The place `n` goes to the lane `n % 8`, and then the lanes are added from the first on. A lane that begins with its first
/// place has what it has after `-0 + x`.
fn sum<K: Numeric + Held, Heard>(
    x: At<K, Heard>,
    places: usize,
    is: &Instructions,
    code: &mut Code<'_>,
) {
    const LANES: usize = 8;
    let count = K::LANE.count();
    let (vectors, whole) = (places.div_ceil(count), places / count);
    let step = LANES / count;
    let kept: Vec<_> = (0..step.min(vectors))
        .map(|first| {
            code.nth(x, first);
            for vector in (first + step..vectors).step_by(step) {
                code.nth(x, vector);
                if vector == whole {
                    // The lanes after the last place take nothing.
                    let last = places % count * K::LANE.size();
                    code.vector(std::array::from_fn(|at| {
                        K::NOTHING.bytes()[at % K::LANE.size()]
                    }));
                    code.shuffle(std::array::from_fn(|at| {
                        let at = if at < last { at } else { at + w::VECTOR };
                        u8::try_from(at).expect("there are 32")
                    }));
                }
                code.write(is.add.lanes);
            }
            code.keep(K::LANE, Width::Lanes)
        })
        .collect();
    for lane in 0..places.min(LANES) {
        code.get(kept[lane / count]);
        code.extract(K::LANE, lane % count);
        if lane > 0 {
            code.write(is.add.one);
        }
    }
}

const NARROW: Both = Both {
    one: F32_OF_F64,
    lanes: F32X4_OF_F64X2,
};
const WIDE: Both = Both {
    one: F64_OF_F32,
    lanes: F64X2_OF_F32X4,
};
/// The low halves of two vectors.
const LOW: [u8; w::VECTOR] = [0, 1, 2, 3, 4, 5, 6, 7, 16, 17, 18, 19, 20, 21, 22, 23];
/// The low half of each lane of `f64` in two vectors.
const LOW_OF_EACH: [u8; w::VECTOR] = [0, 1, 2, 3, 8, 9, 10, 11, 16, 17, 18, 19, 24, 25, 26, 27];

impl Coded for Narrow {
    fn code(&self, code: &mut Code<'_>) {
        match *self {
            Narrow::Arithmetic(of) => arithmetic(&of, &F32, code),
            Narrow::OfWide(x) => code.halves(LOW, |code| {
                code.at(x);
                code.both(NARROW);
            }),
        }
    }
}

impl Coded for Wide {
    fn code(&self, code: &mut Code<'_>) {
        match *self {
            Wide::Arithmetic(of) => arithmetic(&of, &F64, code),
            Wide::OfNarrow(x) => {
                code.low(x);
                code.both(WIDE);
            }
            Wide::Floor(x) => {
                code.at(x);
                code.both(F64_FLOOR);
            }
            Wide::Exponent(x) => exponent(x, code),
            Wide::Scale(x, n) => scale(x, n, code),
        }
    }
}

impl Coded for Compared {
    fn code(&self, code: &mut Code<'_>) {
        let which = |comparison, is: &Instructions| match comparison {
            Comparison::Below => is.below,
            Comparison::Above => is.above,
        };
        match *self {
            Compared::Narrow(comparison, x, y) => {
                code.at(x);
                code.at(y);
                code.both(which(comparison, &F32));
            }
            Compared::Wide(comparison, x, y) => code.halves(LOW_OF_EACH, |code| {
                code.at(x);
                code.at(y);
                code.both(which(comparison, &F64));
            }),
        }
    }
}

/// How many bits of an `f64` are after its exponent.
const FRACTION: i32 = 52;

/// [`exponent`](super::exponent).
fn exponent(x: At<f64>, code: &mut Code<'_>) {
    const ALL: i64 = 0x7ff;
    code.at(x);
    match code.width() {
        Width::One => {
            code.write(BITS_OF_F64);
            code.i64(FRACTION.into());
            code.write(I64_RIGHT);
            code.i64(ALL);
            code.write(I64_AND);
            code.write(F64_OF_I64);
        }
        Width::Lanes => {
            code.i32(FRACTION);
            code.write(I64X2_RIGHT);
            code.vector(twice(ALL));
            code.write(V128_AND);
            code.vector([0; w::VECTOR]);
            code.shuffle(LOW_OF_EACH);
            code.write(F64X2_OF_I32X4);
        }
    }
    code.constant(&1023.0_f64);
    code.both(F64.subtract);
}

/// [`scale`](super::scale). Its loops go round twice at most, so here each is two choices. They are left out when no
/// place has a power above 1022 or below -1022, because then the bits of one `f64` hold it.
fn scale(x: At<f64>, n: At<f64>, code: &mut Code<'_>) {
    let width = code.width();
    code.at(x);
    let scaled = code.keep(Lane::F64, width);
    code.at(n);
    code.both(F64_FLOOR);
    code.constant(&-2200.0_f64);
    code.both(F64_MOST);
    code.constant(&2200.0_f64);
    code.both(F64_LEAST);
    let left = code.keep(Lane::F64, width);

    code.get(left);
    code.both(F64_ABSOLUTE);
    code.constant(&1022.0_f64);
    code.both(F64_AT_MOST);
    if width == Width::Lanes {
        code.write(I64X2_ALL);
    }
    code.write(w::I32_IS_ZERO);
    code.when(|code| {
        for (past, when, power) in [
            (1023.0_f64, F64.above, 1023.0),
            (-1022.0, F64.below, -969.0),
        ] {
            for _ in 0..2 {
                for (value, by, step) in [
                    (scaled, F64.multiply, super::scale(1.0, power)),
                    (left, F64.subtract, power),
                ] {
                    code.get(value);
                    code.constant(&step);
                    code.both(by);
                    code.get(value);
                    code.get(left);
                    code.constant(&past);
                    code.both(when);
                    code.both(w::SELECT);
                    code.set(value);
                }
            }
        }
        // The whole number of a NaN is 0 below, so the NaN goes from the power to what is scaled.
        code.get(left);
        code.get(scaled);
        code.get(left);
        code.get(left);
        code.both(F64_DIFFERS);
        code.both(w::SELECT);
        code.set(scaled);
    });

    code.get(scaled);
    code.get(left);
    match width {
        Width::One => {
            code.write(I64_OF_F64);
            code.i64(1023);
            code.write(I64_ADD);
            code.i64(FRACTION.into());
            code.write(I64_LEFT);
            code.write(F64_OF_BITS);
        }
        Width::Lanes => {
            code.write(I32X4_OF_F64X2);
            code.write(w::I64X2_OF_I32X4);
            code.vector(twice(1023));
            code.write(I64X2_ADD);
            code.i32(FRACTION);
            code.write(I64X2_LEFT);
        }
    }
    code.both(F64.multiply);
}

fn twice(value: i64) -> [u8; w::VECTOR] {
    let bytes = value.to_le_bytes();
    std::array::from_fn(|at| bytes[at % bytes.len()])
}
