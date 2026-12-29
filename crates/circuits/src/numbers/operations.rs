//! The operations on numbers, and what each reading asks of them.

use std::hash::Hash;
use std::ops;

use super::{exponent, scale};
use crate::layer::{All, At, Id};
use crate::readings::Counted;
use crate::run::{Does, Here};
use crate::set::{Kind, Operation};
use crate::text::{Close, Constant, Piece, Writes, Written};

/// The set of the circuits for sound: `f32` and `f64`, with arithmetic.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Numbers;

crate::kinds! {
    Numbers, truths from Compared;
    Narrow: f32,
    Wide: f64,
}

/// What both kinds of number have. It hears an `A` in its own place, and an `E` in every place.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Arithmetic<A, E> {
    Of(Sign, A, A),
    Root(A),
    Sum(E),
}

/// [`Arithmetic`] that gives a `K`.
pub type Over<K> = Arithmetic<At<K>, All<K>>;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Sign {
    Add,
    Subtract,
    Multiply,
    Divide,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Narrow {
    Arithmetic(Over<f32>),
    OfWide(At<f64>),
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Wide {
    Arithmetic(Over<f64>),
    OfNarrow(At<f32>),
    Floor(At<f64>),
    Exponent(At<f64>),
    Scale(At<f64>, At<f64>),
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Comparison {
    Below,
    Above,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Compared {
    Narrow(Comparison, At<f32>, At<f32>),
    Wide(Comparison, At<f64>, At<f64>),
}

/// A kind of number: `f32` or `f64`.
pub trait Numeric:
    Kind<Numbers>
    + Copy
    + PartialOrd
    + ops::Add<Output = Self>
    + ops::Sub<Output = Self>
    + ops::Mul<Output = Self>
    + ops::Div<Output = Self>
{
    /// What a sum begins with, so that a sum of zeros keeps their sign.
    #[doc(hidden)]
    const NOTHING: Self;

    #[doc(hidden)]
    fn arithmetic(arithmetic: Over<Self>) -> <Self as Kind<Numbers>>::Operation;
    #[doc(hidden)]
    fn compared(comparison: Comparison, x: At<Self>, y: At<Self>) -> Compared;
    #[doc(hidden)]
    #[must_use]
    fn root(self) -> Self;
}

macro_rules! number {
    ($kind:ident, $layer:ident, $name:literal) => {
        impl Kind<Numbers> for $kind {
            type Operation = $layer;

            /// Its bits: a zero has its sign, and all NaN are one.
            fn same(&self) -> impl Eq + Hash {
                if self.is_nan() { $kind::NAN } else { *self }.to_bits()
            }
        }

        impl Numeric for $kind {
            const NOTHING: Self = -0.0;

            fn arithmetic(arithmetic: Over<Self>) -> $layer {
                $layer::Arithmetic(arithmetic)
            }

            fn compared(comparison: Comparison, x: At<Self>, y: At<Self>) -> Compared {
                Compared::$layer(comparison, x, y)
            }

            fn root(self) -> Self {
                self.sqrt()
            }
        }

        impl Constant<Numbers> for $kind {
            const NAME: &'static str = $name;

            /// As short as it can be and still the same.
            fn constant(&self) -> Piece {
                let text = format!("{self:?}");
                let text = text.strip_suffix(".0").unwrap_or(&text);
                let close = if text.starts_with('-') {
                    SUM
                } else {
                    Close::Atom
                };
                (close, text.to_owned())
            }
        }
    };
}
number!(f32, Narrow, "");
number!(f64, Wide, "f64");

impl<K: Numeric> Over<K> {
    fn moved(&self, to: &dyn Fn(Id) -> Id) -> Self {
        match *self {
            Arithmetic::Of(sign, x, y) => Arithmetic::Of(sign, x.moved(to), y.moved(to)),
            Arithmetic::Root(x) => Arithmetic::Root(x.moved(to)),
            Arithmetic::Sum(x) => Arithmetic::Sum(x.moved(to)),
        }
    }

    fn run(&self, here: &Here<'_, Numbers>) -> K {
        match *self {
            Arithmetic::Of(sign, x, y) => {
                let (x, y) = (*here.at(x), *here.at(y));
                match sign {
                    Sign::Add => x + y,
                    Sign::Subtract => x - y,
                    Sign::Multiply => x * y,
                    Sign::Divide => x / y,
                }
            }
            Arithmetic::Root(x) => here.at(x).root(),
            Arithmetic::Sum(x) => {
                let mut lanes = [K::NOTHING; 8];
                for (place, value) in here.all(x).iter().enumerate() {
                    lanes[place % 8] = lanes[place % 8] + *value;
                }
                lanes.into_iter().fold(K::NOTHING, |sum, lane| sum + lane)
            }
        }
    }

    fn write(&self, part: &dyn Fn(Id, Close) -> String) -> Piece {
        match *self {
            Arithmetic::Of(sign, x, y) => {
                let (sign, close, right) = match sign {
                    Sign::Add => ("+", SUM, PRODUCT),
                    Sign::Subtract => ("-", SUM, PRODUCT),
                    Sign::Multiply => ("*", PRODUCT, Close::Applied),
                    Sign::Divide => ("/", PRODUCT, Close::Applied),
                };
                (
                    close,
                    format!("{} {sign} {}", part(x.id(), close), part(y.id(), right)),
                )
            }
            Arithmetic::Root(x) => call("sqrt", part, x),
            Arithmetic::Sum(x) => (Close::Open, format!("sum n: {}", part(x.id(), Close::Open))),
        }
    }

    fn count(&self, places: &dyn Fn(Id) -> usize) -> usize {
        match self {
            Arithmetic::Of(..) | Arithmetic::Root(_) => 1,
            Arithmetic::Sum(x) => places(x.id()).saturating_sub(1),
        }
    }
}

impl Operation for Narrow {
    fn moved(&self, to: &dyn Fn(Id) -> Id) -> Self {
        match self {
            Narrow::Arithmetic(arithmetic) => Narrow::Arithmetic(arithmetic.moved(to)),
            Narrow::OfWide(x) => Narrow::OfWide(x.moved(to)),
        }
    }
}

impl Operation for Wide {
    fn moved(&self, to: &dyn Fn(Id) -> Id) -> Self {
        match self {
            Wide::Arithmetic(arithmetic) => Wide::Arithmetic(arithmetic.moved(to)),
            Wide::OfNarrow(x) => Wide::OfNarrow(x.moved(to)),
            Wide::Floor(x) => Wide::Floor(x.moved(to)),
            Wide::Exponent(x) => Wide::Exponent(x.moved(to)),
            Wide::Scale(x, n) => Wide::Scale(x.moved(to), n.moved(to)),
        }
    }
}

impl Operation for Compared {
    fn moved(&self, to: &dyn Fn(Id) -> Id) -> Self {
        match self {
            Compared::Narrow(comparison, x, y) => {
                Compared::Narrow(*comparison, x.moved(to), y.moved(to))
            }
            Compared::Wide(comparison, x, y) => {
                Compared::Wide(*comparison, x.moved(to), y.moved(to))
            }
        }
    }
}

impl Does<Numbers, f32> for Narrow {
    fn run(&self, here: &Here<'_, Numbers>) -> f32 {
        match *self {
            Narrow::Arithmetic(arithmetic) => arithmetic.run(here),
            #[expect(
                clippy::cast_possible_truncation,
                reason = "`narrow` is the nearest `f32`"
            )]
            Narrow::OfWide(x) => *here.at(x) as f32,
        }
    }
}

impl Does<Numbers, f64> for Wide {
    fn run(&self, here: &Here<'_, Numbers>) -> f64 {
        match *self {
            Wide::Arithmetic(arithmetic) => arithmetic.run(here),
            Wide::OfNarrow(x) => f64::from(*here.at(x)),
            Wide::Floor(x) => here.at(x).floor(),
            Wide::Exponent(x) => exponent(*here.at(x)),
            Wide::Scale(x, n) => scale(*here.at(x), *here.at(n)),
        }
    }
}

impl Does<Numbers, bool> for Compared {
    fn run(&self, here: &Here<'_, Numbers>) -> bool {
        fn compare<K: PartialOrd>(comparison: Comparison, x: &K, y: &K) -> bool {
            match comparison {
                Comparison::Below => x < y,
                Comparison::Above => x > y,
            }
        }
        match *self {
            Compared::Narrow(comparison, x, y) => compare(comparison, here.at(x), here.at(y)),
            Compared::Wide(comparison, x, y) => compare(comparison, here.at(x), here.at(y)),
        }
    }
}

const COMPARISON: Close = Close::Operator(1);
const SUM: Close = Close::Operator(2);
const PRODUCT: Close = Close::Operator(3);

impl Writes for Numbers {
    const WORDS: &'static [&'static str] = &[
        "sum", "sqrt", "wide", "narrow", "floor", "exponent", "scale", "inf", "NaN",
    ];
}

fn call<K>(name: &str, part: &dyn Fn(Id, Close) -> String, x: At<K>) -> Piece {
    (
        Close::Atom,
        format!("{name}({})", part(x.id(), Close::Open)),
    )
}

impl Written for Narrow {
    fn write(&self, part: &dyn Fn(Id, Close) -> String) -> Piece {
        match self {
            Narrow::Arithmetic(arithmetic) => arithmetic.write(part),
            Narrow::OfWide(x) => call("narrow", part, *x),
        }
    }
}

impl Written for Wide {
    fn write(&self, part: &dyn Fn(Id, Close) -> String) -> Piece {
        match self {
            Wide::Arithmetic(arithmetic) => arithmetic.write(part),
            Wide::OfNarrow(x) => call("wide", part, *x),
            Wide::Floor(x) => call("floor", part, *x),
            Wide::Exponent(x) => call("exponent", part, *x),
            Wide::Scale(x, n) => {
                let (x, n) = (part(x.id(), Close::Open), part(n.id(), Close::Open));
                (Close::Atom, format!("scale({x}, {n})"))
            }
        }
    }
}

impl Written for Compared {
    fn write(&self, part: &dyn Fn(Id, Close) -> String) -> Piece {
        let (comparison, x, y) = match self {
            Compared::Narrow(comparison, x, y) => (comparison, x.id(), y.id()),
            Compared::Wide(comparison, x, y) => (comparison, x.id(), y.id()),
        };
        let sign = match comparison {
            Comparison::Below => "<",
            Comparison::Above => ">",
        };
        (
            COMPARISON,
            format!("{} {sign} {}", part(x, SUM), part(y, SUM)),
        )
    }
}

impl Counted for Narrow {
    fn count(&self, places: &dyn Fn(Id) -> usize) -> usize {
        match self {
            Narrow::Arithmetic(arithmetic) => arithmetic.count(places),
            Narrow::OfWide(_) => 1,
        }
    }
}

impl Counted for Wide {
    fn count(&self, places: &dyn Fn(Id) -> usize) -> usize {
        match self {
            Wide::Arithmetic(arithmetic) => arithmetic.count(places),
            Wide::OfNarrow(_) | Wide::Floor(_) | Wide::Exponent(_) | Wide::Scale(..) => 1,
        }
    }
}

impl Counted for Compared {
    fn count(&self, _: &dyn Fn(Id) -> usize) -> usize {
        1
    }
}
