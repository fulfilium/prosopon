//! Values of Rust that stand for signals. Each operation writes a layer in the table of its circuit and gives the signal
//! of that layer.

use std::cell::{Cell, RefCell};
use std::marker::PhantomData;
use std::ops;

use clocked::Clock;

use crate::circuit::{ClockName, Node, Table};
use crate::layer::{
    At, Comparison, Held, Id, Kind, Layer, Narrow, Number, Numeric, Operation, Term, Wide,
};

/// The table that a circuit is written in. `'p` belongs to one table, so signals of two circuits do not meet.
#[derive(Clone, Copy)]
pub struct Sheet<'p>(&'p RefCell<Table>, PhantomData<Cell<&'p ()>>);

/// A function from the ticks of the clock `C` to values of the kind `K`, or `N` such functions, one for each place.
pub struct Signal<'p, C, K, const N: usize = 1> {
    sheet: Sheet<'p>,
    at: At<K>,
    clock: PhantomData<C>,
}

impl<C, K, const N: usize> Clone for Signal<'_, C, K, N> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<C, K, const N: usize> Copy for Signal<'_, C, K, N> {}

impl<'p> Sheet<'p> {
    pub(crate) fn new(table: &'p RefCell<Table>) -> Self {
        Sheet(table, PhantomData)
    }

    fn write<C: Clock, K, const N: usize>(self, layer: Held) -> Signal<'p, C, K, N> {
        let nodes = &mut self.0.borrow_mut().nodes;
        nodes.push(Node {
            clock: ClockName::of::<C>(),
            places: N,
            layer,
        });
        Signal {
            sheet: self,
            at: At::new(Id(nodes.len() - 1)),
            clock: PhantomData,
        }
    }

    fn term<C: Clock, K: Kind, const N: usize>(
        self,
        term: Term<K, At<K>, At<bool>>,
    ) -> Signal<'p, C, K, N> {
        self.write(K::layer(term))
    }

    pub(crate) fn input<C: Clock, K: Kind, const N: usize>(
        self,
        name: &str,
    ) -> Signal<'p, C, K, N> {
        self.term(Term::Input).named(name)
    }

    /// The signal that is `value` at each tick.
    pub fn always<C: Clock, K: Kind, const N: usize>(self, value: K) -> Signal<'p, C, K, N> {
        self.term(Term::Is(value))
    }

    /// A loop. `body` is given each signal of `cuts` at an earlier tick, and returns those signals, in the same order,
    /// with what the loop is for. There is no other name for a definition that comes later, so a loop without a `delay`
    /// or a `latest` cannot be written.
    pub fn feedback<Q: Cuts<'p>, O>(
        self,
        cuts: Q,
        body: impl FnOnce(Q::Earlier) -> (Q::Now, O),
    ) -> O {
        let earlier = cuts.open(self);
        let (now, out) = body(earlier);
        cuts.close(earlier, now);
        out
    }
}

/// A signal at an earlier tick, for a signal on the clock `F` that is given later: at the last tick of `F` before this one
/// of `C`, or `first` when there was none.
pub struct Earlier<C, F, K, const N: usize> {
    first: K,
    clocks: PhantomData<(C, F)>,
}

/// `first` at the first tick, and then the signal one tick before.
pub fn delay<C, K, const N: usize>(first: K) -> Earlier<C, C, K, N> {
    latest(first)
}

/// The signal of another clock at its last tick before this one, or `first` when there was none.
pub fn latest<C, F, K, const N: usize>(first: K) -> Earlier<C, F, K, N> {
    Earlier {
        first,
        clocks: PhantomData,
    }
}

impl<C: Clock, F: Clock, K: Kind, const N: usize> Earlier<C, F, K, N> {
    /// The signal `now` at the earlier tick.
    pub fn of(self, now: Signal<'_, F, K, N>) -> Signal<'_, C, K, N> {
        now.sheet.feedback(self, |earlier| (now, earlier))
    }
}

/// What a loop passes: a `delay`, a `latest`, or a tuple of these.
pub trait Cuts<'p> {
    /// The signals at the earlier tick.
    type Earlier: Copy;
    /// The same signals now.
    type Now;

    #[doc(hidden)]
    fn open(&self, sheet: Sheet<'p>) -> Self::Earlier;
    #[doc(hidden)]
    fn close(self, earlier: Self::Earlier, now: Self::Now);
}

impl<'p, C: Clock, F: Clock, K: Kind, const N: usize> Cuts<'p> for Earlier<C, F, K, N> {
    type Earlier = Signal<'p, C, K, N>;
    type Now = Signal<'p, F, K, N>;

    fn open(&self, sheet: Sheet<'p>) -> Self::Earlier {
        // It is a part of itself until `close`, which `feedback` calls before anybody can read the table.
        let itself = At::new(Id(sheet.0.borrow().nodes.len()));
        sheet.term(Term::Earlier {
            first: self.first,
            of: itself,
        })
    }

    fn close(self, earlier: Self::Earlier, now: Self::Now) {
        earlier.sheet.0.borrow_mut().nodes[earlier.at.id().0].layer = K::layer(Term::Earlier {
            first: self.first,
            of: now.at,
        });
    }
}

macro_rules! cuts {
    ($($cut:ident $at:tt),+) => {
        impl<'p, $($cut: Cuts<'p>),+> Cuts<'p> for ($($cut,)+) {
            type Earlier = ($($cut::Earlier,)+);
            type Now = ($($cut::Now,)+);

            fn open(&self, sheet: Sheet<'p>) -> Self::Earlier {
                ($(self.$at.open(sheet),)+)
            }

            fn close(self, earlier: Self::Earlier, now: Self::Now) {
                $(self.$at.close(earlier.$at, now.$at);)+
            }
        }
    };
}
cuts!(A 0, B 1);
cuts!(A 0, B 1, D 2);
cuts!(A 0, B 1, D 2, E 3);
cuts!(A 0, B 1, D 2, E 3, G 4);
cuts!(A 0, B 1, D 2, E 3, G 4, H 5);

/// A signal, or a number or a truth that stands for the signal that is always it.
pub trait Given<'p, C, K, const N: usize> {
    #[doc(hidden)]
    fn on(self, sheet: Sheet<'p>) -> Signal<'p, C, K, N>;
}

impl<'p, C, K: Kind, const N: usize> Given<'p, C, K, N> for Signal<'p, C, K, N> {
    fn on(self, _: Sheet<'p>) -> Signal<'p, C, K, N> {
        self
    }
}

impl<'p, C: Clock, K: Kind, const N: usize> Given<'p, C, K, N> for K {
    fn on(self, sheet: Sheet<'p>) -> Signal<'p, C, K, N> {
        sheet.always(self)
    }
}

/// `then` at the ticks where `when` holds, and else `otherwise`. Both are worked out at each tick, so a delay in the one
/// that is not heard goes on.
pub fn choose<'p, C: Clock, K: Kind, const N: usize>(
    when: Signal<'p, C, bool, N>,
    then: impl Given<'p, C, K, N>,
    otherwise: impl Given<'p, C, K, N>,
) -> Signal<'p, C, K, N> {
    let sheet = when.sheet;
    let (then, otherwise) = (then.on(sheet).at, otherwise.on(sheet).at);
    sheet.term(Term::Choose {
        when: when.at,
        then,
        otherwise,
    })
}

impl<C: Clock, K: Kind, const N: usize> Signal<'_, C, K, N> {
    pub(crate) fn at(self) -> At<K> {
        self.at
    }

    /// The same signal, which the text calls `name`. [`named!`](crate::named) says the name of a variable once.
    #[must_use]
    pub fn named(self, name: &str) -> Self {
        self.sheet
            .0
            .borrow_mut()
            .names
            .push((self.at.id(), name.to_owned()));
        self
    }
}

impl<'p, C: Clock, K: Kind> Signal<'p, C, K> {
    /// This signal in each of `N` places.
    #[must_use]
    pub fn each<const N: usize>(self) -> Signal<'p, C, K, N> {
        self.sheet.term(Term::Each(self.at))
    }
}

impl<'p, C: Clock, K: Numeric, const N: usize> Signal<'p, C, K, N> {
    fn compared(
        self,
        comparison: Comparison,
        y: impl Given<'p, C, K, N>,
    ) -> Signal<'p, C, bool, N> {
        self.sheet
            .write(K::compared(comparison, self.at, y.on(self.sheet).at))
    }

    /// Whether it is below `y`, `<`.
    #[must_use]
    pub fn below(self, y: impl Given<'p, C, K, N>) -> Signal<'p, C, bool, N> {
        self.compared(Comparison::Below, y)
    }

    /// Whether it is above `y`, `>`.
    #[must_use]
    pub fn above(self, y: impl Given<'p, C, K, N>) -> Signal<'p, C, bool, N> {
        self.compared(Comparison::Above, y)
    }

    #[must_use]
    pub fn sqrt(self) -> Self {
        self.sheet.write(K::number(Number::Root(self.at)))
    }

    /// The sum of all places, down each of eight lanes and then across them, as `clocked::Together` adds.
    #[must_use]
    pub fn sum(self) -> Signal<'p, C, K> {
        self.sheet.write(K::number(Number::Sum(self.at)))
    }
}

impl<'p, C: Clock, const N: usize> Signal<'p, C, f32, N> {
    /// The same number as an `f64`.
    #[must_use]
    pub fn wide(self) -> Signal<'p, C, f64, N> {
        self.sheet.write(Layer::Wide(Wide::OfNarrow(self.at)))
    }
}

impl<'p, C: Clock, const N: usize> Signal<'p, C, f64, N> {
    /// The nearest `f32`.
    #[must_use]
    pub fn narrow(self) -> Signal<'p, C, f32, N> {
        self.sheet.write(Layer::Narrow(Narrow::OfWide(self.at)))
    }

    /// The largest whole number that is not above it.
    #[must_use]
    pub fn floor(self) -> Self {
        self.sheet.write(Layer::Wide(Wide::Floor(self.at)))
    }

    /// The power of two in it, as [`numbers::exponent`](crate::numbers::exponent).
    #[must_use]
    pub fn exponent(self) -> Self {
        self.sheet.write(Layer::Wide(Wide::Exponent(self.at)))
    }

    /// It times two to the `n`, as [`numbers::scale`](crate::numbers::scale).
    #[must_use]
    pub fn scale(self, n: impl Given<'p, C, f64, N>) -> Self {
        self.sheet
            .write(Layer::Wide(Wide::Scale(self.at, n.on(self.sheet).at)))
    }
}

/// Each `let` in it, with the name of its variable as the name in the text.
///
/// ```
/// use circuits::{Circuit, On, named};
/// struct Sound;
/// impl clocked::Clock for Sound {}
///
/// let square = Circuit::<On<Sound, f32, f32>>::new("square", ("x", "out"), |_, x| {
///     named! {
///         let more = x + 1.0;
///     }
///     more * more
/// });
/// assert_eq!(square.to_string(), "square(x) -> out\n  more = x + 1\n  out  = more * more\n");
/// ```
#[macro_export]
macro_rules! named {
    ($(let $name:ident = $signal:expr;)+) => {
        $(let $name = $signal.named(stringify!($name));)+
    };
}

macro_rules! operator {
    ($($operator:ident $call:ident $operation:ident,)+) => {$(
        impl<C: Clock, K: Numeric, const N: usize> ops::$operator for Signal<'_, C, K, N> {
            type Output = Self;

            fn $call(self, y: Self) -> Self {
                self.sheet.write(K::number(Number::Operation(Operation::$operation, self.at, y.at)))
            }
        }
        operator!(f32: $operator $call);
        operator!(f64: $operator $call);
    )+};
    ($kind:ident: $operator:ident $call:ident) => {
        impl<C: Clock, const N: usize> ops::$operator<$kind> for Signal<'_, C, $kind, N> {
            type Output = Self;

            fn $call(self, y: $kind) -> Self {
                ops::$operator::$call(self, self.sheet.always::<C, $kind, N>(y))
            }
        }

        impl<'p, C: Clock, const N: usize> ops::$operator<Signal<'p, C, $kind, N>> for $kind {
            type Output = Signal<'p, C, $kind, N>;

            fn $call(self, y: Self::Output) -> Self::Output {
                ops::$operator::$call(y.sheet.always::<C, $kind, N>(self), y)
            }
        }
    };
}
operator! {
    Add add Add,
    Sub sub Subtract,
    Mul mul Multiply,
    Div div Divide,
}
