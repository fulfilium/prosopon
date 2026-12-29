//! The meaning of a program: each layer is a function of the tick, written here straight from the table of
//! `docs/machine-language.md` §1. It keeps nothing from one tick to another but what it already knows of the same function.

use std::cell::RefCell;

use clocked::Lanes;

use super::bits::Bits;
use crate::layer::{
    At, Comparison, Id, Layer, Narrow, Number, Numeric, Operation, Term, Truth, Wide,
};
use crate::numbers::{exponent, scale};
use crate::program::{ClockName, Faces, Program};

pub struct Meaning<'a, F: Faces> {
    program: &'a Program<F>,
    /// The clock of each tick, in the order in which they come.
    order: &'a [ClockName],
    /// The value of each layer in each place at each tick of its clock, once it is known.
    known: RefCell<Vec<Vec<Option<u64>>>>,
}

impl<'a, F: Faces> Meaning<'a, F> {
    /// `inputs` gives an input in a place at a tick of its clock.
    pub fn new(
        program: &'a Program<F>,
        order: &'a [ClockName],
        inputs: impl Fn(Id, usize, usize) -> u64,
    ) -> Self {
        let known = program.layers().map(|(id, node)| {
            let ticks = order.iter().filter(|clock| **clock == node.clock).count();
            let known = |at: usize| match node.layer.term() {
                Some(Term::Input) => Some(inputs(id, at % node.places, at / node.places)),
                _ => None,
            };
            (0..ticks * node.places).map(known).collect()
        });
        Meaning {
            program,
            order,
            known: RefCell::new(known.collect()),
        }
    }

    pub fn bits(&self, id: Id, place: usize, tick: usize) -> u64 {
        let at = tick * self.program.layer(id).places + place;
        let known = self.known.borrow()[id.0][at];
        known.unwrap_or_else(|| {
            let bits = self.worked_out(id, place, tick);
            self.known.borrow_mut()[id.0][at] = Some(bits);
            bits
        })
    }

    fn at<K: Bits>(&self, at: At<K>, place: usize, tick: usize) -> K {
        K::from_bits(self.bits(at.id(), place, tick))
    }

    #[expect(
        clippy::cast_possible_truncation,
        reason = "`narrow` is the nearest `f32`"
    )]
    fn worked_out(&self, id: Id, p: usize, t: usize) -> u64 {
        match self.program.layer(id).layer {
            Layer::Narrow(Narrow::Number(Number::Sum(x))) => {
                let mut lanes = vec![];
                for from in (0..self.program.layer(x.id()).places).step_by(8) {
                    let places = from..self.program.layer(x.id()).places;
                    lanes.push(Lanes(std::array::from_fn(|lane| {
                        let place = places.clone().nth(lane);
                        place.map_or(-0.0, |place| self.at(x, place, t))
                    })));
                }
                lanes.into_iter().sum::<f32>().bits()
            }
            Layer::Narrow(Narrow::Number(number)) => self.number(id, number, p, t).bits(),
            Layer::Narrow(Narrow::OfWide(x)) => (self.at(x, p, t) as f32).bits(),
            Layer::Wide(Wide::Number(number)) => self.number(id, number, p, t).bits(),
            Layer::Wide(Wide::OfNarrow(x)) => f64::from(self.at(x, p, t)).bits(),
            Layer::Wide(Wide::Floor(x)) => self.at(x, p, t).floor().bits(),
            Layer::Wide(Wide::Exponent(x)) => exponent(self.at(x, p, t)).bits(),
            Layer::Wide(Wide::Scale(x, n)) => scale(self.at(x, p, t), self.at(n, p, t)).bits(),
            Layer::Truth(Truth::Term(term)) => self.term(id, term, p, t).bits(),
            Layer::Truth(Truth::Narrow(Comparison::Below, x, y)) => {
                (self.at(x, p, t) < self.at(y, p, t)).bits()
            }
            Layer::Truth(Truth::Narrow(Comparison::Above, x, y)) => {
                (self.at(x, p, t) > self.at(y, p, t)).bits()
            }
            Layer::Truth(Truth::Wide(Comparison::Below, x, y)) => {
                (self.at(x, p, t) < self.at(y, p, t)).bits()
            }
            Layer::Truth(Truth::Wide(Comparison::Above, x, y)) => {
                (self.at(x, p, t) > self.at(y, p, t)).bits()
            }
        }
    }

    fn number<K: Numeric + Bits>(
        &self,
        id: Id,
        number: Number<K, At<K>, At<bool>>,
        p: usize,
        t: usize,
    ) -> K {
        match number {
            Number::Term(term) => self.term(id, term, p, t),
            Number::Operation(Operation::Add, x, y) => self.at(x, p, t) + self.at(y, p, t),
            Number::Operation(Operation::Subtract, x, y) => self.at(x, p, t) - self.at(y, p, t),
            Number::Operation(Operation::Multiply, x, y) => self.at(x, p, t) * self.at(y, p, t),
            Number::Operation(Operation::Divide, x, y) => self.at(x, p, t) / self.at(y, p, t),
            Number::Root(x) => self.at(x, p, t).root(),
            Number::Sum(x) => {
                let places = 0..self.program.layer(x.id()).places;
                let lane = |lane| {
                    let lane = places.clone().skip(lane).step_by(8);
                    lane.fold(K::NOTHING, |sum, place| sum + self.at(x, place, t))
                };
                (0..8).map(lane).fold(K::NOTHING, |sum, lane| sum + lane)
            }
        }
    }

    fn term<K: Bits>(&self, id: Id, term: Term<K, At<K>, At<bool>>, p: usize, t: usize) -> K {
        match term {
            Term::Is(value) => value,
            Term::Input => unreachable!("the inputs are known"),
            Term::Choose {
                when,
                then,
                otherwise,
            } => {
                if self.at(when, p, t) {
                    self.at(then, p, t)
                } else {
                    self.at(otherwise, p, t)
                }
            }
            Term::Earlier { first, of } => {
                let clock = self.program.layer(id).clock;
                let from = self.program.layer(of.id()).clock;
                match self.before(clock, t, from) {
                    0 => first,
                    ticks => self.at(of, p, ticks - 1),
                }
            }
            Term::Each(one) => self.at(one, 0, t),
        }
    }

    /// How many ticks `from` made before the tick `t` of `clock`.
    fn before(&self, clock: ClockName, t: usize, from: ClockName) -> usize {
        let mut ticks = self
            .order
            .iter()
            .enumerate()
            .filter(|(_, of)| **of == clock);
        let (here, _) = ticks.nth(t).expect("a tick of the order");
        self.order[..here].iter().filter(|of| **of == from).count()
    }
}
