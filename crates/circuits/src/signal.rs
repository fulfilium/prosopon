//! Values of Rust that stand for signals. Each operation writes a layer in the table of its circuit and gives the signal
//! of that layer.

use std::cell::{Cell, RefCell};
use std::marker::PhantomData;

use clocked::Clock;

use crate::circuit::{Call, Circuit, ClockName, Node, On, Single, Table, Values};
use crate::layer::{All, At, Id, Layer, listed};
use crate::set::{Kind, Set};
use crate::spans::Spans;

/// The table that a circuit is written in. `'p` belongs to one table, so signals of two circuits do not meet.
#[derive(Clone, Copy)]
pub struct Sheet<'p, S: Set>(&'p RefCell<Table<S>>, PhantomData<Cell<&'p ()>>);

/// Where signals come from that no layer of the table gives.
#[derive(Clone, Copy)]
pub enum Source {
    Outside,
    /// The outputs of a call, of which the layer `first` is the first one.
    Call {
        call: usize,
        first: usize,
    },
}

/// A function from the ticks of the clock `C` to values of the kind `K` of the set `S`, or `N` such functions, one for each
/// place.
pub struct Signal<'p, S: Set, C, K, const N: usize = 1> {
    sheet: Sheet<'p, S>,
    at: At<K>,
    clock: PhantomData<C>,
}

impl<S: Set, C, K, const N: usize> Clone for Signal<'_, S, C, K, N> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<S: Set, C, K, const N: usize> Copy for Signal<'_, S, C, K, N> {}

impl<'p, S: Set> Sheet<'p, S> {
    pub(crate) fn new(table: &'p RefCell<Table<S>>) -> Self {
        Sheet(table, PhantomData)
    }

    fn write<C: Clock, K: Kind<S>, const N: usize>(
        self,
        layer: Layer<S, K>,
    ) -> Signal<'p, S, C, K, N> {
        let nodes = &mut self.0.borrow_mut().nodes;
        nodes.push(Node {
            clock: ClockName::of::<C>(),
            places: N,
            layer: K::held(layer),
        });
        Signal {
            sheet: self,
            at: At::new(Id(nodes.len() - 1)),
            clock: PhantomData,
        }
    }

    /// The next signal that `from` gives.
    pub(crate) fn brought<C: Clock, K: Kind<S>, const N: usize>(
        self,
        from: Source,
    ) -> Signal<'p, S, C, K, N> {
        let layer = match from {
            Source::Outside => Layer::Input,
            Source::Call { call, first } => Layer::Output {
                call,
                output: self.0.borrow().nodes.len() - first,
            },
        };
        self.write(layer)
    }

    fn called<C: Clock, I: Values<S>, O: Values<S>>(
        self,
        circuit: &Circuit<S, On<C, I, O>>,
        places: usize,
        inputs: &I::Ports,
    ) -> Source {
        let Table { nodes, calls, .. } = &mut *self.0.borrow_mut();
        let first = nodes.len();
        calls.push(Call {
            definition: circuit.definition.clone(),
            places,
            first,
            inputs: listed(|list| {
                I::moved(inputs, &|id| {
                    list(id);
                    id
                });
            }),
        });
        Source::Call {
            call: calls.len() - 1,
            first,
        }
    }

    /// Gives names to layers.
    pub(crate) fn named(self, name: impl FnOnce(&mut Vec<(Id, String)>)) {
        name(&mut self.0.borrow_mut().names);
    }

    /// The outputs of `circuit` when it hears `inputs`. Each call has a state of its own. The circuit that is written here
    /// has `circuit` as a definition, with those of the same name and the same equations as one.
    ///
    /// ```
    /// use circuits::{On, delay, numbers::Circuit};
    /// struct Sound;
    /// impl clocked::Clock for Sound {}
    ///
    /// let sum = Circuit::<On<Sound, f32, f32>>::new("total", ("x", "all"), |p, x| {
    ///     p.feedback(delay(0.0), |last| {
    ///         let all = last + x;
    ///         (all, all)
    ///     })
    /// });
    /// let twice = Circuit::<On<Sound, f32, f32>>::new("twice", ("x", "out"), |p, x| {
    ///     p.call(&sum, p.call(&sum, x))
    /// });
    /// let mut sound = clocked::Runner::new(Sound);
    /// let mut run = twice.start();
    /// assert_eq!([1.0; 3].map(|x| run.step(sound.tick(), x)), [1.0, 3.0, 6.0]);
    /// assert_eq!(
    ///     twice.to_string(),
    ///     "twice(x) -> out\n  out = total(total(x))\n\ntotal(x) -> all\n  all = delay 0 all + x\n",
    /// );
    /// ```
    pub fn call<C: Clock, I: Values<S>, O: Values<S>>(
        self,
        circuit: &Circuit<S, On<C, I, O>>,
        inputs: I::Signals<'p, C>,
    ) -> O::Signals<'p, C> {
        O::signals::<C>(self, self.called(circuit, 1, &I::ports::<C>(&inputs)))
    }

    /// The outputs of a copy of `circuit` for each of `N` places. The copy in a place hears the inputs in that place, and
    /// has a state of its own. Each input and each output of `circuit` has one place, and it may have more of them inside.
    ///
    /// ```
    /// use circuits::{On, delay, numbers::Circuit};
    /// struct Sound;
    /// impl clocked::Clock for Sound {}
    ///
    /// let total = Circuit::<On<Sound, f32, f32>>::new("total", ("x", "all"), |p, x| {
    ///     p.feedback(delay(0.0), |last| {
    ///         let all = last + x;
    ///         (all, all)
    ///     })
    /// });
    /// let totals = Circuit::<On<Sound, [f32; 3], [f32; 3]>>::new("totals", ("x", "out"), |p, x| {
    ///     p.call_each(&total, x)
    /// });
    /// let mut sound = clocked::Runner::new(Sound);
    /// let mut run = totals.start();
    /// run.step(sound.tick(), [1.0, 10.0, 100.0]);
    /// assert_eq!(run.step(sound.tick(), [1.0, 1.0, 1.0]), [2.0, 11.0, 101.0]);
    /// assert!(totals.to_string().starts_with("totals(x[3]) -> out[3]\n  out[n] = total(x[n])\n"));
    /// ```
    ///
    /// Rust refuses a definition with a port of more places:
    ///
    /// ```compile_fail,E0277
    /// use circuits::{On, numbers::Circuit};
    /// struct Sound;
    /// impl clocked::Clock for Sound {}
    ///
    /// let sum = Circuit::<On<Sound, [f32; 8], f32>>::new("sum", ("x", "out"), |_, x| x.sum());
    /// Circuit::<On<Sound, f32, [f32; 3]>>::new("sums", ("x", "out"), |p, x| p.call_each(&sum, x));
    /// ```
    pub fn call_each<C: Clock, I: Single<S>, O: Single<S>, const N: usize>(
        self,
        circuit: &Circuit<S, On<C, I, O>>,
        inputs: I::Each<'p, C, N>,
    ) -> O::Each<'p, C, N> {
        O::brought(self, self.called(circuit, N, &I::given(&inputs)))
    }

    /// The signal that is `value` at each tick.
    pub fn always<C: Clock, K: Kind<S>, const N: usize>(self, value: K) -> Signal<'p, S, C, K, N> {
        self.write(Layer::Is(value))
    }

    /// A loop. `body` is given each signal of `cuts` at an earlier tick, and returns those signals, in the same order,
    /// with what the loop is for. There is no other name for a definition that comes later, so a loop without a `delay`
    /// or a `latest` cannot be written.
    pub fn feedback<Q: Cuts<'p, S>, O>(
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

impl<C: Clock, F: Clock, K, const N: usize> Earlier<C, F, K, N> {
    /// The signal `now` at the earlier tick.
    pub fn of<S: Set>(self, now: Signal<'_, S, F, K, N>) -> Signal<'_, S, C, K, N>
    where
        K: Kind<S>,
    {
        now.sheet.feedback(self, |earlier| (now, earlier))
    }
}

/// What a loop passes: a `delay`, a `latest`, or a tuple of these.
pub trait Cuts<'p, S: Set> {
    /// The signals at the earlier tick.
    type Earlier: Copy;
    /// The same signals now.
    type Now;

    #[doc(hidden)]
    fn open(&self, sheet: Sheet<'p, S>) -> Self::Earlier;
    #[doc(hidden)]
    fn close(self, earlier: Self::Earlier, now: Self::Now);
}

impl<'p, S: Set, C: Clock, F: Clock, K: Kind<S>, const N: usize> Cuts<'p, S>
    for Earlier<C, F, K, N>
{
    type Earlier = Signal<'p, S, C, K, N>;
    type Now = Signal<'p, S, F, K, N>;

    fn open(&self, sheet: Sheet<'p, S>) -> Self::Earlier {
        // It is a part of itself until `close`, which `feedback` calls before anybody can read the table.
        let itself = At::new(Id(sheet.0.borrow().nodes.len()));
        sheet.write(Layer::Earlier {
            first: self.first.clone(),
            of: itself,
        })
    }

    fn close(self, earlier: Self::Earlier, now: Self::Now) {
        earlier.sheet.0.borrow_mut().nodes[earlier.at.id().0].layer = K::held(Layer::Earlier {
            first: self.first,
            of: now.at,
        });
    }
}

macro_rules! cuts {
    ($($cut:ident $at:tt),+) => {
        impl<'p, S: Set, $($cut: Cuts<'p, S>),+> Cuts<'p, S> for ($($cut,)+) {
            type Earlier = ($($cut::Earlier,)+);
            type Now = ($($cut::Now,)+);

            fn open(&self, sheet: Sheet<'p, S>) -> Self::Earlier {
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

/// A signal, or a value that stands for the signal that is always it.
pub trait Given<'p, S: Set, C, K, const N: usize> {
    #[doc(hidden)]
    fn on(self, sheet: Sheet<'p, S>) -> Signal<'p, S, C, K, N>;
}

impl<'p, S: Set, C, K: Kind<S>, const N: usize> Given<'p, S, C, K, N> for Signal<'p, S, C, K, N> {
    fn on(self, _: Sheet<'p, S>) -> Signal<'p, S, C, K, N> {
        self
    }
}

impl<'p, S: Set, C: Clock, K: Kind<S>, const N: usize> Given<'p, S, C, K, N> for K {
    fn on(self, sheet: Sheet<'p, S>) -> Signal<'p, S, C, K, N> {
        sheet.always(self)
    }
}

/// `then` at the ticks where `when` holds, and else `otherwise`. Both live at each tick, so a delay in the one that is
/// not heard goes on.
pub fn choose<'p, S: Set, C: Clock, K: Kind<S>, const N: usize>(
    when: Signal<'p, S, C, bool, N>,
    then: impl Given<'p, S, C, K, N>,
    otherwise: impl Given<'p, S, C, K, N>,
) -> Signal<'p, S, C, K, N> {
    let sheet = when.sheet;
    let (then, otherwise) = (then.on(sheet).at, otherwise.on(sheet).at);
    sheet.write(Layer::Choose {
        when: when.at,
        then,
        otherwise,
    })
}

impl<S: Set, C: Clock, K: Kind<S>, const N: usize> Signal<'_, S, C, K, N> {
    pub(crate) fn at(self) -> At<K> {
        self.at
    }

    /// The signal on this one's sheet that is always `value`.
    pub(crate) fn like(self, value: K) -> Self {
        self.sheet.always(value)
    }

    /// The same signal, which the text calls `name`. [`named!`](crate::named) says the name of a variable once.
    #[must_use]
    pub fn named(self, name: &str) -> Self {
        self.sheet
            .named(|names| names.push((self.at.id(), name.to_owned())));
        self
    }
}

impl<'p, S: Set, C: Clock, K: Kind<S>> Signal<'p, S, C, K> {
    /// This signal in each of `N` places.
    #[must_use]
    pub fn each<const N: usize>(self) -> Signal<'p, S, C, K, N> {
        self.along(&Spans::whole())
    }
}

impl<'p, S: Set, C: Clock, K: Kind<S>, const N: usize> Signal<'p, S, C, K, N> {
    /// An operation of the set on this signal, in each place.
    #[must_use]
    pub fn apply<L: Kind<S>>(
        self,
        operation: impl FnOnce(At<K>) -> L::Operation,
    ) -> Signal<'p, S, C, L, N> {
        self.sheet.write(Layer::Operation(operation(self.at)))
    }

    /// An operation of the set on this signal and `other`, in each place.
    #[must_use]
    pub fn with<J: Kind<S>, L: Kind<S>>(
        self,
        other: impl Given<'p, S, C, J, N>,
        operation: impl FnOnce(At<K>, At<J>) -> L::Operation,
    ) -> Signal<'p, S, C, L, N> {
        let other = other.on(self.sheet).at;
        self.sheet
            .write(Layer::Operation(operation(self.at, other)))
    }

    /// An operation of the set on each run of places of this signal, such as a sum: one value for each run.
    #[must_use]
    pub fn across<L: Kind<S>, const FEW: usize>(
        self,
        spans: &Spans<N, FEW>,
        operation: impl FnOnce(All<K>) -> L::Operation,
    ) -> Signal<'p, S, C, L, FEW> {
        let operation = operation(self.at.all(spans.0.clone()));
        self.sheet.write(Layer::Operation(operation))
    }

    /// The value of this signal for the run that each place belongs to: the force of its key, at each partial.
    #[must_use]
    pub fn along<const MANY: usize>(self, spans: &Spans<MANY, N>) -> Signal<'p, S, C, K, MANY> {
        self.sheet.write(Layer::Each(self.at, spans.0.clone()))
    }
}

/// Signals of one clock that go into a definition or come out of it: one, or a tuple of these.
pub trait Signals<'p, S: Set, C: Clock>: Sized {
    /// What they carry at a tick.
    type Values: Values<S>;

    #[doc(hidden)]
    fn sheet(&self) -> Sheet<'p, S>;
    /// These signals, as [`Values`] knows them. They are the same type, which Rust would lose for other sheets if it were a
    /// bound here.
    #[doc(hidden)]
    fn known(self) -> Within<'p, S, C, Self::Values>;
    #[doc(hidden)]
    fn from_known(known: Within<'p, S, C, Self::Values>) -> Self;
}

impl<'p, S: Set, C: Clock, K: Kind<S>, const N: usize> Signals<'p, S, C>
    for Signal<'p, S, C, K, N>
{
    type Values = [K; N];

    fn sheet(&self) -> Sheet<'p, S> {
        self.sheet
    }

    fn known(self) -> Self {
        self
    }

    fn from_known(known: Self) -> Self {
        known
    }
}

macro_rules! signals {
    ($($signals:ident $at:tt),+) => {
        impl<'p, S: Set, C: Clock, $($signals: Signals<'p, S, C>),+> Signals<'p, S, C> for ($($signals,)+) {
            type Values = ($($signals::Values,)+);

            fn sheet(&self) -> Sheet<'p, S> {
                self.0.sheet()
            }

            fn known(self) -> Within<'p, S, C, Self::Values> {
                ($(self.$at.known(),)+)
            }

            fn from_known(known: Within<'p, S, C, Self::Values>) -> Self {
                ($($signals::from_known(known.$at),)+)
            }
        }
    };
}
signals!(A 0, B 1);
signals!(A 0, B 1, D 2);
signals!(A 0, B 1, D 2, E 3);
signals!(A 0, B 1, D 2, E 3, G 4);
signals!(A 0, B 1, D 2, E 3, G 4, H 5);
signals!(A 0, B 1, D 2, E 3, G 4, H 5, J 6);
signals!(A 0, B 1, D 2, E 3, G 4, H 5, J 6, L 7);

type Within<'q, S, C, V> = <V as Values<S>>::Signals<'q, C>;

/// A call of the circuit that `body` writes, for a function that is a definition of the circuit that it is called in. The
/// body runs at each call, and [`Sheet::call`] says which calls are of one definition. The inputs say which circuit it is
/// called in, so a definition without inputs is a [`Circuit`] and is called with [`Sheet::call`].
///
/// ```
/// use circuits::{On, define, numbers::{Circuit, Signal}};
/// struct Sound;
/// impl clocked::Clock for Sound {}
///
/// fn square<'p>(x: Signal<'p, Sound, f32>) -> Signal<'p, Sound, f32> {
///     define("square", ("x", "out"), x, |_, x| x * x)
/// }
/// let fourth = Circuit::<On<Sound, f32, f32>>::new("fourth", ("x", "out"), |_, x| square(square(x)));
/// assert_eq!(
///     fourth.to_string(),
///     "fourth(x) -> out\n  out = square(square(x))\n\nsquare(x) -> out\n  out = x * x\n",
/// );
/// ```
///
/// A function that writes other equations for another number is another definition for each:
///
/// ```
/// # struct Sound;
/// # impl clocked::Clock for Sound {}
/// use circuits::{On, define, numbers::{Circuit, Signal}};
/// fn times<'p>(x: Signal<'p, Sound, f32>, by: f32) -> Signal<'p, Sound, f32> {
///     define("times", ("x", "out"), x, |_, x| x * by)
/// }
/// let sum = Circuit::<On<Sound, f32, f32>>::new("both", ("x", "out"), |_, x| times(x, 2.0) + times(x, 3.0));
/// assert_eq!(
///     sum.to_string(),
///     "both(x) -> out\n  out = times(x) + times2(x)\n\n\
///      times(x) -> out\n  out = x * 2\n\n\
///      times2(x) -> out\n  out = x * 3\n",
/// );
/// ```
///
/// What the body hears are its inputs, and not the signals of the caller:
///
/// ```compile_fail
/// # struct Sound;
/// # impl clocked::Clock for Sound {}
/// use circuits::{define, numbers::Signal};
/// fn sum<'p>(x: Signal<'p, Sound, f32>, y: Signal<'p, Sound, f32>) -> Signal<'p, Sound, f32> {
///     define("sum", ("x", "out"), x, |_, x| x + y)
/// }
/// ```
pub fn define<'p, S: Set, C: Clock, I: Signals<'p, S, C>, O: Signals<'p, S, C>>(
    name: &str,
    names: (
        <I::Values as Values<S>>::Names,
        <O::Values as Values<S>>::Names,
    ),
    inputs: I,
    body: impl for<'q> FnOnce(Sheet<'q, S>, Within<'q, S, C, I::Values>) -> Within<'q, S, C, O::Values>,
) -> O {
    let circuit = Circuit::<S, On<C, I::Values, O::Values>>::new(name, names, body);
    O::from_known(inputs.sheet().call(&circuit, inputs.known()))
}

/// Each `let` in it, with the name of its variable as the name in the text.
///
/// ```
/// use circuits::{On, named, numbers::Circuit};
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
