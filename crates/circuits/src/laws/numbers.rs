//! Random circuits of numbers, and what the operations on numbers mean.

use clocked::{Clock, Lanes};

use super::grow::{Another, Drawn, Grows, Shelves, Tape, Told};
use super::meaning::{Meant, There};
use crate::numbers::operations::{Arithmetic, Compared, Comparison, Narrow, Over, Sign, Wide};
use crate::numbers::{Numbers, Numeric, Sheet, Signal, exponent, scale};
use crate::spans::Spans;

macro_rules! drawn {
    ($kind:ident, $shelf:ident, $edges:expr) => {
        impl Drawn<Numbers> for $kind {
            /// Its bits, and one NaN for all.
            fn told(&self) -> Told {
                let nan = self.is_nan();
                (if nan { Self::NAN } else { *self }).to_be_bytes().to_vec()
            }

            fn edges() -> Vec<Self> {
                $edges.to_vec()
            }

            fn plain(choice: usize) -> Self {
                $kind::from(i16::try_from(choice).expect("one of 33") - 16) / 8.0
            }

            fn shelf<'a, 'p, C, const N: usize>(
                shelves: &'a mut Shelves<'p, Numbers, C, N>,
            ) -> &'a mut Vec<Signal<'p, C, Self, N>> {
                &mut shelves.$shelf
            }

            fn test<'p, C: Clock, const N: usize>(
                x: Signal<'p, C, Self, N>,
                y: Signal<'p, C, Self, N>,
            ) -> Signal<'p, C, bool, N> {
                x.below(y)
            }
        }
    };
}
drawn!(
    f32,
    value,
    [
        0.0,
        -0.0,
        0.1,
        16_777_216.0,
        1.0e-45,
        f32::MAX,
        f32::INFINITY,
        f32::NAN
    ]
);
drawn!(
    f64,
    other,
    [
        0.0,
        -0.0,
        0.1,
        1100.0,
        -1074.0,
        5.0e-324,
        f64::MAX,
        f64::INFINITY,
        f64::NAN
    ]
);

fn number<'p, K: Drawn<Numbers> + Numeric, C: Clock, const N: usize>(
    shelves: &mut Shelves<'p, Numbers, C, N>,
    sheet: Sheet<'p>,
    tape: &mut Tape<'_>,
) {
    let (x, y) = (
        shelves.pick::<K>(sheet, tape),
        shelves.pick::<K>(sheet, tape),
    );
    match tape.below(7) {
        0 => shelves.put(x + y),
        1 => shelves.put(x - y),
        2 => shelves.put(x * y),
        3 => shelves.put(x / y),
        4 => shelves.put(x.sqrt()),
        5 => shelves.put(x.below(y)),
        _ => shelves.put(x.above(y)),
    }
}

impl Grows for Numbers {
    type Value = f32;
    type Other = f64;

    fn operation<'p, C: Clock, const N: usize>(
        shelves: &mut Shelves<'p, Self, C, N>,
        sheet: Sheet<'p>,
        tape: &mut Tape<'_>,
    ) {
        let x: Signal<'p, C, f64, N> = shelves.pick(sheet, tape);
        match tape.below(9) {
            0..=2 => number::<f32, C, N>(shelves, sheet, tape),
            3 | 4 => number::<f64, C, N>(shelves, sheet, tape),
            5 => shelves.put(x.narrow()),
            6 => {
                let narrow = shelves.pick::<f32>(sheet, tape);
                shelves.put(narrow.wide());
            }
            7 => shelves.put(if tape.below(2) == 0 {
                x.floor()
            } else {
                x.exponent()
            }),
            _ => {
                let n = shelves.pick::<f64>(sheet, tape);
                shelves.put(x.scale(n));
            }
        }
    }

    fn across<'p, C: Clock, const MANY: usize, const FEW: usize>(
        few: &mut Shelves<'p, Self, C, FEW>,
        many: &mut Shelves<'p, Self, C, MANY>,
        runs: &Spans<MANY, FEW>,
        sheet: Sheet<'p>,
        tape: &mut Tape<'_>,
    ) {
        match tape.below(2) {
            0 => few.put(many.pick::<f32>(sheet, tape).sums(runs)),
            _ => few.put(many.pick::<f64>(sheet, tape).sums(runs)),
        }
    }
}

impl<K: Numeric> Another for Over<K> {
    fn another(&self) -> Self {
        match self {
            Arithmetic::Of(Sign::Add, x, y) => Arithmetic::Of(Sign::Subtract, *x, *y),
            Arithmetic::Of(Sign::Subtract, x, y) => Arithmetic::Of(Sign::Subtract, *y, *x),
            Arithmetic::Of(Sign::Multiply, x, y) => Arithmetic::Of(Sign::Divide, *x, *y),
            Arithmetic::Of(Sign::Divide, x, y) => Arithmetic::Of(Sign::Add, *x, *y),
            Arithmetic::Root(x) => Arithmetic::Of(Sign::Multiply, *x, *x),
            Arithmetic::Sum(x) => Arithmetic::Sum(x.another()),
        }
    }
}

impl Another for Narrow {
    fn another(&self) -> Self {
        match self {
            Narrow::Arithmetic(arithmetic) => Narrow::Arithmetic(arithmetic.another()),
            Narrow::OfWide(x) => Narrow::OfWide(*x),
        }
    }
}

impl Another for Wide {
    fn another(&self) -> Self {
        match self {
            Wide::Arithmetic(arithmetic) => Wide::Arithmetic(arithmetic.another()),
            Wide::OfNarrow(x) => Wide::OfNarrow(*x),
            Wide::Floor(x) => Wide::Exponent(*x),
            Wide::Exponent(x) => Wide::Arithmetic(Arithmetic::Root(*x)),
            Wide::Scale(x, n) => Wide::Scale(*n, *x),
        }
    }
}

impl Another for Compared {
    fn another(&self) -> Self {
        let other = |comparison| match comparison {
            Comparison::Below => Comparison::Above,
            Comparison::Above => Comparison::Below,
        };
        match *self {
            Compared::Narrow(comparison, x, y) => Compared::Narrow(other(comparison), x, y),
            Compared::Wide(comparison, x, y) => Compared::Wide(other(comparison), x, y),
        }
    }
}

fn arithmetic<K: Numeric>(
    arithmetic: &Over<K>,
    there: &There<'_, Numbers>,
    sum: impl Fn(Vec<K>) -> K,
) -> K {
    let (value, operations) = match arithmetic {
        Arithmetic::Of(Sign::Add, x, y) => (there.at(*x) + there.at(*y), 1),
        Arithmetic::Of(Sign::Subtract, x, y) => (there.at(*x) - there.at(*y), 1),
        Arithmetic::Of(Sign::Multiply, x, y) => (there.at(*x) * there.at(*y), 1),
        Arithmetic::Of(Sign::Divide, x, y) => (there.at(*x) / there.at(*y), 1),
        Arithmetic::Root(x) => (there.at(*x).root(), 1),
        Arithmetic::Sum(x) => {
            let all = there.all(x);
            let between = all.len().saturating_sub(1);
            (sum(all), between)
        }
    };
    there.did(operations);
    value
}

impl Meant<Numbers, f32> for Narrow {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "`narrow` is the nearest `f32`"
    )]
    fn meant(&self, there: &There<'_, Numbers>) -> f32 {
        match self {
            Narrow::Arithmetic(of) => arithmetic(of, there, |all| {
                let eight = |all: &[f32]| {
                    Lanes(std::array::from_fn(|lane| {
                        all.get(lane).copied().unwrap_or(-0.0)
                    }))
                };
                all.chunks(8).map(eight).sum()
            }),
            Narrow::OfWide(x) => {
                there.did(1);
                there.at(*x) as f32
            }
        }
    }
}

impl Meant<Numbers, f64> for Wide {
    fn meant(&self, there: &There<'_, Numbers>) -> f64 {
        let value = match self {
            Wide::Arithmetic(of) => {
                return arithmetic(of, there, |all| {
                    let lane = |lane| {
                        all.iter()
                            .skip(lane)
                            .step_by(8)
                            .fold(-0.0, |sum, x| sum + x)
                    };
                    (0..8).map(lane).fold(-0.0, |sum, lane| sum + lane)
                });
            }
            Wide::OfNarrow(x) => f64::from(there.at(*x)),
            Wide::Floor(x) => there.at(*x).floor(),
            Wide::Exponent(x) => exponent(there.at(*x)),
            Wide::Scale(x, n) => scale(there.at(*x), there.at(*n)),
        };
        there.did(1);
        value
    }
}

impl Meant<Numbers, bool> for Compared {
    fn meant(&self, there: &There<'_, Numbers>) -> bool {
        there.did(1);
        match *self {
            Compared::Narrow(Comparison::Below, x, y) => there.at(x) < there.at(y),
            Compared::Narrow(Comparison::Above, x, y) => there.at(x) > there.at(y),
            Compared::Wide(Comparison::Below, x, y) => there.at(x) < there.at(y),
            Compared::Wide(Comparison::Above, x, y) => there.at(x) > there.at(y),
        }
    }
}
