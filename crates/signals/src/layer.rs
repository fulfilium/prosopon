//! One layer of a program: a construct of `docs/machine-language.md` §1 with something in the place of each of its parts.

use std::cell::RefCell;
use std::fmt::Debug;
use std::marker::PhantomData;
use std::ops;

use crate::store::Stored;

/// A layer of a program's table, whatever its kind.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Id(pub(crate) usize);

/// A layer whose values are of the kind `K`.
#[derive(Debug)]
pub struct At<K>(Id, PhantomData<K>);

impl<K> At<K> {
    pub(crate) fn new(id: Id) -> Self {
        At(id, PhantomData)
    }

    #[must_use]
    pub fn id(self) -> Id {
        self.0
    }
}

impl<K> Clone for At<K> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<K> Copy for At<K> {}

/// `+ - * /`.
#[derive(Clone, Copy, Debug)]
pub enum Operation {
    Add,
    Subtract,
    Multiply,
    Divide,
}

/// `<` and `>`.
#[derive(Clone, Copy, Debug)]
pub enum Comparison {
    Below,
    Above,
}

/// What each kind has. `A` stands for a part of the same kind and `T` for a truth.
#[derive(Clone, Copy, Debug)]
pub enum Term<K, A, T> {
    Is(K),
    Input,
    Choose {
        when: T,
        then: A,
        otherwise: A,
    },
    /// `of` at the last tick of its clock before this one: a `delay` when it is on the clock of this layer, and else a
    /// `latest`.
    Earlier {
        first: K,
        of: A,
    },
    /// One value for each place.
    Each(A),
}

/// What both kinds of number have.
#[derive(Clone, Copy, Debug)]
pub enum Number<K, A, T> {
    Term(Term<K, A, T>),
    Operation(Operation, A, A),
    Root(A),
    Sum(A),
}

#[derive(Clone, Copy, Debug)]
pub enum Narrow<N, W, T> {
    Number(Number<f32, N, T>),
    OfWide(W),
}

#[derive(Clone, Copy, Debug)]
pub enum Wide<N, W, T> {
    Number(Number<f64, W, T>),
    OfNarrow(N),
    Floor(W),
    Exponent(W),
    Scale(W, W),
}

#[derive(Clone, Copy, Debug)]
pub enum Truth<N, W, T> {
    Term(Term<bool, T, T>),
    Narrow(Comparison, N, N),
    Wide(Comparison, W, W),
}

/// One layer, with `N` for a part that is an `f32`, `W` for one that is an `f64` and `T` for one that is a truth. A truth
/// is not a number and the two kinds of number do not meet, so no layer has one in the place of another.
#[derive(Clone, Copy, Debug)]
pub enum Layer<N, W, T> {
    Narrow(Narrow<N, W, T>),
    Wide(Wide<N, W, T>),
    Truth(Truth<N, W, T>),
}

/// A layer as a program holds it.
pub type Held = Layer<At<f32>, At<f64>, At<bool>>;

impl<K, A, T> Term<K, A, T> {
    fn map<B, U>(self, a: impl Fn(A) -> B, t: impl Fn(T) -> U) -> Term<K, B, U> {
        match self {
            Term::Is(value) => Term::Is(value),
            Term::Input => Term::Input,
            Term::Choose {
                when,
                then,
                otherwise,
            } => Term::Choose {
                when: t(when),
                then: a(then),
                otherwise: a(otherwise),
            },
            Term::Earlier { first, of } => Term::Earlier { first, of: a(of) },
            Term::Each(one) => Term::Each(a(one)),
        }
    }
}

impl<K, A, T> Number<K, A, T> {
    fn map<B, U>(self, a: impl Fn(A) -> B, t: impl Fn(T) -> U) -> Number<K, B, U> {
        match self {
            Number::Term(term) => Number::Term(term.map(a, t)),
            Number::Operation(operation, x, y) => Number::Operation(operation, a(x), a(y)),
            Number::Root(x) => Number::Root(a(x)),
            Number::Sum(x) => Number::Sum(a(x)),
        }
    }
}

impl<N, W, T> Layer<N, W, T> {
    /// The same layer with other parts.
    pub fn map<M, X, U>(
        self,
        narrow: impl Fn(N) -> M,
        wide: impl Fn(W) -> X,
        truth: impl Fn(T) -> U,
    ) -> Layer<M, X, U> {
        match self {
            Layer::Narrow(layer) => Layer::Narrow(match layer {
                Narrow::Number(number) => Narrow::Number(number.map(narrow, truth)),
                Narrow::OfWide(x) => Narrow::OfWide(wide(x)),
            }),
            Layer::Wide(layer) => Layer::Wide(match layer {
                Wide::Number(number) => Wide::Number(number.map(wide, truth)),
                Wide::OfNarrow(x) => Wide::OfNarrow(narrow(x)),
                Wide::Floor(x) => Wide::Floor(wide(x)),
                Wide::Exponent(x) => Wide::Exponent(wide(x)),
                Wide::Scale(x, n) => Wide::Scale(wide(x), wide(n)),
            }),
            Layer::Truth(layer) => Layer::Truth(match layer {
                Truth::Term(term) => Truth::Term(term.map(&truth, &truth)),
                Truth::Narrow(comparison, x, y) => Truth::Narrow(comparison, narrow(x), narrow(y)),
                Truth::Wide(comparison, x, y) => Truth::Wide(comparison, wide(x), wide(y)),
            }),
        }
    }
}

impl Held {
    /// The layers that this one has as its parts, one for each place where it has one.
    #[must_use]
    pub fn parts(self) -> Vec<Id> {
        let parts = RefCell::default();
        let _ = self.read(|id| Vec::push(&mut parts.borrow_mut(), id));
        parts.into_inner()
    }

    /// The layer with what `read` gives for each part, for a reading that treats the kinds the same.
    pub fn read<A>(self, read: impl Fn(Id) -> A) -> Layer<A, A, A> {
        self.map(|n| read(n.id()), |w| read(w.id()), |t| read(t.id()))
    }

    /// The layer of a table in which each part stands at `moved`, which keeps its kind.
    pub(crate) fn moved(self, moved: impl Fn(Id) -> Id) -> Held {
        self.map(
            |n| At::new(moved(n.id())),
            |w| At::new(moved(w.id())),
            |t| At::new(moved(t.id())),
        )
    }
}

/// What a delay or a crossing keeps: its first value, and what it takes the next one from.
#[derive(Clone, Copy, Debug)]
pub struct Cut<K> {
    pub first: K,
    pub of: At<K>,
}

/// A [`Cut`] of each kind.
#[derive(Clone, Copy, Debug)]
pub enum Kept {
    Narrow(Cut<f32>),
    Wide(Cut<f64>),
    Truth(Cut<bool>),
}

impl Held {
    /// What a layer of any kind can be, without its value when it is one.
    #[must_use]
    pub fn term(self) -> Option<Term<(), Id, Id>> {
        #[expect(clippy::needless_pass_by_value, reason = "it is made here")]
        fn plain<K>(term: Term<K, Id, Id>) -> Term<(), Id, Id> {
            match term {
                Term::Is(_) => Term::Is(()),
                Term::Input => Term::Input,
                Term::Choose {
                    when,
                    then,
                    otherwise,
                } => Term::Choose {
                    when,
                    then,
                    otherwise,
                },
                Term::Earlier { first: _, of } => Term::Earlier { first: (), of },
                Term::Each(one) => Term::Each(one),
            }
        }
        match self.read(|id| id) {
            Layer::Narrow(Narrow::Number(Number::Term(term))) => Some(plain(term)),
            Layer::Wide(Wide::Number(Number::Term(term))) => Some(plain(term)),
            Layer::Truth(Truth::Term(term)) => Some(plain(term)),
            Layer::Narrow(_) | Layer::Wide(_) | Layer::Truth(_) => None,
        }
    }

    /// What the layer keeps from one tick to another, when it is a delay or a crossing.
    #[must_use]
    pub fn kept(self) -> Option<Kept> {
        match self {
            Layer::Narrow(Narrow::Number(Number::Term(Term::Earlier { first, of }))) => {
                Some(Kept::Narrow(Cut { first, of }))
            }
            Layer::Wide(Wide::Number(Number::Term(Term::Earlier { first, of }))) => {
                Some(Kept::Wide(Cut { first, of }))
            }
            Layer::Truth(Truth::Term(Term::Earlier { first, of })) => {
                Some(Kept::Truth(Cut { first, of }))
            }
            Layer::Narrow(_) | Layer::Wide(_) | Layer::Truth(_) => None,
        }
    }
}

/// What a value of a signal is: `f32`, `f64` or a truth.
pub trait Kind: Copy + Debug + Default + Stored + 'static {
    fn layer(term: Term<Self, At<Self>, At<bool>>) -> Held;
}

/// A kind of number.
pub trait Numeric:
    Kind
    + PartialOrd
    + ops::Add<Output = Self>
    + ops::Sub<Output = Self>
    + ops::Mul<Output = Self>
    + ops::Div<Output = Self>
{
    /// What a sum begins with, so that a sum of zeros keeps their sign.
    const NOTHING: Self;

    fn number(number: Number<Self, At<Self>, At<bool>>) -> Held;
    fn compared(comparison: Comparison, x: At<Self>, y: At<Self>) -> Held;
    #[must_use]
    fn root(self) -> Self;
}

macro_rules! number {
    ($kind:ident, $layer:ident) => {
        impl Kind for $kind {
            fn layer(term: Term<Self, At<Self>, At<bool>>) -> Held {
                Self::number(Number::Term(term))
            }
        }

        impl Numeric for $kind {
            const NOTHING: Self = -0.0;

            fn number(number: Number<Self, At<Self>, At<bool>>) -> Held {
                Layer::$layer($layer::Number(number))
            }

            fn compared(comparison: Comparison, x: At<Self>, y: At<Self>) -> Held {
                Layer::Truth(Truth::$layer(comparison, x, y))
            }

            fn root(self) -> Self {
                self.sqrt()
            }
        }
    };
}
number!(f32, Narrow);
number!(f64, Wide);

impl Kind for bool {
    fn layer(term: Term<Self, At<Self>, At<bool>>) -> Held {
        Layer::Truth(Truth::Term(term))
    }
}
