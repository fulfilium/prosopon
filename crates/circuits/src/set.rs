//! What a use brings to the core: a set of operations, with the kinds of value that they are between.
//!
//! [`kinds!`](crate::kinds) lists the kinds of a set, and [`Kind`] and [`Operation`] say what they are. Each reading then
//! asks for what it uses and no more, in the module of the reading. Its [`Ask`] says what that is.

use std::fmt::Debug;
use std::hash::Hash;

use crate::layer::{At, Layer, Shape, To};

/// A set of operations, for which [`kinds!`](crate::kinds) writes this.
///
/// It owes its circuits four laws. An operation gives the same value for the same values of its parts.
/// [`moved`](Operation::moved) moves each part of it. Two values that are the same by [`same`](Kind::same) are so for each
/// operation. And two constants or two operations that are not the same have two texts. A set that
/// [compiles](crate::wasm::Compiles) owes a fifth, which [`Coded`](crate::wasm::Coded) says.
pub trait Set: Copy + Eq + Hash + Debug + 'static {
    /// Its operations that give a truth.
    type Truth: Operation;
    /// A layer of any of its kinds.
    #[doc(hidden)]
    type Layers: Clone + Eq + Hash + Debug;
    /// The values of each of its kinds.
    #[doc(hidden)]
    type Rows: Default;

    #[doc(hidden)]
    fn truth(layer: Layer<Self, bool>) -> Self::Layers;
    #[doc(hidden)]
    fn truths(rows: &Self::Rows) -> &Vec<bool>;
    #[doc(hidden)]
    fn truths_mut(rows: &mut Self::Rows) -> &mut Vec<bool>;

    // What the core asks of a layer whose kind it need not know.
    #[doc(hidden)]
    fn shape(layer: &Self::Layers) -> Shape<'_>;
    #[doc(hidden)]
    fn moved(layer: &Self::Layers, to: &To<'_>) -> Self::Layers;
    #[doc(hidden)]
    fn started(
        layer: Self::Layers,
        again: At<bool>,
        places: usize,
        row: usize,
    ) -> Vec<Self::Layers>;
}

/// A kind of value of the set `S`. Every set has truths, which are `bool`.
pub trait Kind<S: Set>: Member<S> + Clone + Debug + 'static {
    /// The operations that give it.
    type Operation: Operation;

    /// Two values are the same when what this gives is equal.
    fn same(&self) -> impl Eq + Hash;
}

/// An operation with its parts: an [`At`] for each that it hears in its own place, and an [`All`](crate::All) for one that
/// it hears in a run of places. Two are equal when they are the same operation on the same parts.
pub trait Operation: Clone + Eq + Hash + Debug + 'static {
    /// The same operation, with each part where `to` puts it. The readings find the parts of an operation by this.
    #[must_use]
    fn moved(&self, to: &To<'_>) -> Self;
}

impl<S: Set> Kind<S> for bool {
    type Operation = S::Truth;

    fn same(&self) -> impl Eq + Hash {
        *self
    }
}

/// The place of a kind in the list of its set.
#[doc(hidden)]
pub trait Member<S: Set>: Sized {
    fn held(layer: Layer<S, Self>) -> S::Layers
    where
        Self: Kind<S>;
    fn rows(rows: &S::Rows) -> &Vec<Self>;
    fn rows_mut(rows: &mut S::Rows) -> &mut Vec<Self>;
}

impl<S: Set> Member<S> for bool {
    fn held(layer: Layer<S, bool>) -> S::Layers {
        S::truth(layer)
    }

    fn rows(rows: &S::Rows) -> &Vec<bool> {
        S::truths(rows)
    }

    fn rows_mut(rows: &mut S::Rows) -> &mut Vec<bool> {
        S::truths_mut(rows)
    }
}

/// What a reading asks of one layer. Its answer is of one type, whatever the kind of the layer.
#[doc(hidden)]
pub trait Question<S: Set> {
    type Answer;
}

/// The answer for a layer of the kind `K`. The bounds of an implementation are what the reading asks of a set.
#[doc(hidden)]
pub trait Ask<S: Set, K: Kind<S>>: Question<S> {
    fn ask(self, layer: &Layer<S, K>) -> Self::Answer;
}

/// Each kind of this set has an answer to `Q`.
#[doc(hidden)]
pub trait Answers<Q: Question<Self>>: Set {
    fn answer(layer: &Self::Layers, question: Q) -> Q::Answer;
}

/// Makes a type a [`Set`], from a name for each of its kinds. It writes `Layers` and `Rows` beside it, so a module has one
/// set. The type after `truths from` has the operations that give a truth.
///
/// What each kind is stands in its [`Kind`], and each reading asks for traits of its own. This set has a run and no text:
///
/// ```
/// use circuits::{At, Circuit, Does, Here, Kind, On, Operation, To, choose, delay, kinds};
///
/// /// Heaps that are put on each other.
/// #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
/// pub struct Heaps;
///
/// kinds! {
///     Heaps, truths from Bare;
///     Heap: Vec<u8>,
/// }
///
/// #[derive(Clone, PartialEq, Eq, Hash, Debug)]
/// pub struct Over(At<Vec<u8>>, At<Vec<u8>>);
///
/// #[derive(Clone, PartialEq, Eq, Hash, Debug)]
/// pub struct Bare(At<Vec<u8>>);
///
/// impl Kind<Heaps> for Vec<u8> {
///     type Operation = Over;
///
///     fn same(&self) -> impl Eq + std::hash::Hash {
///         self
///     }
/// }
///
/// impl Operation for Over {
///     fn moved(&self, to: &To<'_>) -> Self {
///         Over(self.0.moved(to), self.1.moved(to))
///     }
/// }
///
/// impl Operation for Bare {
///     fn moved(&self, to: &To<'_>) -> Self {
///         Bare(self.0.moved(to))
///     }
/// }
///
/// impl Does<Heaps, Vec<u8>> for Over {
///     fn run(&self, here: &Here<'_, Heaps>) -> Vec<u8> {
///         [here.at(self.0).as_slice(), here.at(self.1)].concat()
///     }
/// }
///
/// impl Does<Heaps, bool> for Bare {
///     fn run(&self, here: &Here<'_, Heaps>) -> bool {
///         here.at(self.0).is_empty()
///     }
/// }
///
/// struct Hour;
/// impl clocked::Clock for Hour {}
///
/// // An hour that brings nothing clears the heap.
/// let heap = Circuit::<Heaps, On<Hour, Vec<u8>, Vec<u8>>>::new("heap", ("more", "all"), |p, more| {
///     p.feedback(delay(vec![]), |all| {
///         let all = choose(more.apply(Bare), vec![], more.with(all, Over));
///         (all, all)
///     })
/// });
/// let (mut hour, mut run) = (clocked::Runner::new(Hour), heap.start());
/// let mut hour = |more| run.step(hour.tick(), more);
/// assert_eq!([hour(vec![1]), hour(vec![2, 3]), hour(vec![])], [vec![1], vec![2, 3, 1], vec![]]);
/// ```
#[macro_export]
macro_rules! kinds {
    (
        $set:ident, truths from $truth:ty;
        $($name:ident: $kind:ty),* $(,)?
    ) => {
        #[doc(hidden)]
        #[derive(Clone, PartialEq, Eq, Hash, Debug)]
        pub enum Layers {
            Truth($crate::parts::Layer<$set, bool>),
            $($name($crate::parts::Layer<$set, $kind>),)*
        }

        #[doc(hidden)]
        #[derive(Default)]
        #[allow(non_snake_case, reason = "each is called as its kind")]
        pub struct Rows {
            Truth: Vec<bool>,
            $($name: Vec<$kind>,)*
        }

        impl $crate::Set for $set {
            type Truth = $truth;
            type Layers = Layers;
            type Rows = Rows;

            fn truth(layer: $crate::parts::Layer<Self, bool>) -> Layers {
                Layers::Truth(layer)
            }

            fn truths(rows: &Rows) -> &Vec<bool> {
                &rows.Truth
            }

            fn truths_mut(rows: &mut Rows) -> &mut Vec<bool> {
                &mut rows.Truth
            }

            fn shape(layer: &Layers) -> $crate::parts::Shape<'_> {
                match layer {
                    Layers::Truth(layer) => layer.shape(),
                    $(Layers::$name(layer) => layer.shape(),)*
                }
            }

            fn moved(layer: &Layers, to: &$crate::To<'_>) -> Layers {
                match layer {
                    Layers::Truth(layer) => Layers::Truth(layer.moved(to)),
                    $(Layers::$name(layer) => Layers::$name(layer.moved(to)),)*
                }
            }

            fn started(
                layer: Layers,
                again: $crate::At<bool>,
                places: usize,
                row: usize,
            ) -> Vec<Layers> {
                match layer {
                    Layers::Truth(layer) => layer.started(again, places, row),
                    $(Layers::$name(layer) => layer.started(again, places, row),)*
                }
            }
        }

        impl<Q> $crate::parts::Answers<Q> for $set
        where
            Q: $crate::parts::Ask<$set, bool> $(+ $crate::parts::Ask<$set, $kind>)*,
        {
            fn answer(layer: &Layers, question: Q) -> Q::Answer {
                match layer {
                    Layers::Truth(layer) => question.ask(layer),
                    $(Layers::$name(layer) => question.ask(layer),)*
                }
            }
        }

        $(
            impl $crate::parts::Member<$set> for $kind {
                fn held(layer: $crate::parts::Layer<$set, Self>) -> Layers {
                    Layers::$name(layer)
                }

                fn rows(rows: &Rows) -> &Vec<Self> {
                    &rows.$name
                }

                fn rows_mut(rows: &mut Rows) -> &mut Vec<Self> {
                    &mut rows.$name
                }
            }

            $crate::plain_value!([] $set, $kind);
        )*
    };
}
