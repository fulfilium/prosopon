//! A circuit: a table of layers, with names for some of them, and what goes in and out of it on each of its clocks.

use std::any::{TypeId, type_name};
use std::cell::RefCell;
use std::fmt;
use std::marker::PhantomData;

use clocked::Clock;
use clocked::wiring::short;

use crate::layer::{At, Id, Layer, Shape, parts};
use crate::set::{Kind, Set};
use crate::signal::{Sheet, Signal};
use crate::store::Store;

/// Which clock a layer is on.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ClockName {
    id: TypeId,
    name: &'static str,
}

impl ClockName {
    pub(crate) fn of<C: Clock>() -> Self {
        ClockName {
            id: TypeId::of::<C>(),
            name: type_name::<C>(),
        }
    }

    /// The name of its type, which two clocks may share.
    pub(crate) fn short(self) -> String {
        short(self.name)
    }
}

/// A layer in its table, on a clock and with its number of places.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Node<S: Set> {
    pub clock: ClockName,
    pub places: usize,
    pub(crate) layer: S::Layers,
}

impl<S: Set> Node<S> {
    /// Its construct, with its parts when they are wiring.
    pub(crate) fn shape(&self) -> Shape {
        S::shape(&self.layer)
    }

    /// The layers that it has as its parts, one for each place where it has one.
    #[must_use]
    pub fn parts(&self) -> Vec<Id> {
        parts::<S>(&self.layer)
    }

    pub(crate) fn is_cut(&self) -> bool {
        matches!(self.shape(), Shape::Earlier(_))
    }

    /// The node of a table in which each part stands where `to` puts it.
    pub(crate) fn moved(&self, to: &dyn Fn(Id) -> Id) -> Self {
        Node {
            layer: S::moved(&self.layer, to),
            ..*self
        }
    }
}

pub struct Table<S: Set> {
    pub nodes: Vec<Node<S>>,
    /// In the order in which they were given. A layer may have several.
    pub names: Vec<(Id, String)>,
}

impl<S: Set> Table<S> {
    pub fn node(&self, id: Id) -> &Node<S> {
        &self.nodes[id.0]
    }

    pub fn is_input(&self, id: Id) -> bool {
        matches!(self.node(id).shape(), Shape::Input)
    }
}

/// A function from input signals to output signals, as data, over the operations of the set `S`. For numbers it is
/// [`numbers::Circuit`](crate::numbers::Circuit), which says the set already. `F` says what goes in and out: [`On`] for
/// one clock, and a pair of these for two.
///
/// This is a circuit written down as data, and [`clocked::Circuit`] is the trait of a step written in Rust.
///
/// A layer has only earlier layers of the table as its parts, except through a delay or a crossing, so the order of the
/// table is an order in which a tick can be worked out.
pub struct Circuit<S: Set, F: Faces<S>> {
    pub(crate) name: String,
    pub(crate) table: Table<S>,
    pub(crate) outputs: Vec<(Id, String)>,
    pub(crate) ports: (F::Into, F::From),
}

impl<S: Set, F: Faces<S>> Circuit<S, F> {
    /// The circuit that `body` writes. `names` are for the text: those of the inputs, and those of the outputs.
    ///
    /// ```
    /// use circuits::{On, delay, numbers::Circuit};
    /// struct Sound;
    /// impl clocked::Clock for Sound {}
    ///
    /// let string = Circuit::<On<Sound, (f32, f32, f32), f32>>::new(
    ///     "string",
    ///     (("cos", "sin", "kick"), "out"),
    ///     |p, (cos, sin, kick)| {
    ///         p.feedback((delay(0.0), delay(0.0)), |(v, s)| {
    ///             let hit = s - kick;
    ///             let out = v * sin + hit * cos;
    ///             ((v * cos - hit * sin, out), out)
    ///         })
    ///     },
    /// );
    /// let mut sound = clocked::Runner::new(Sound);
    /// let mut run = string.start();
    /// assert_eq!(run.step(sound.tick(), (0.0, 1.0, -0.5)), 0.0);
    /// ```
    ///
    /// Two kinds of number do not meet:
    ///
    /// ```compile_fail,E0277
    /// # struct Sound;
    /// # impl clocked::Clock for Sound {}
    /// use circuits::{On, numbers::Circuit};
    /// Circuit::<On<Sound, (f32, f64), f32>>::new("p", (("a", "b"), "out"), |_, (a, b)| a + b);
    /// ```
    ///
    /// Nor do two sizes:
    ///
    /// ```compile_fail,E0277
    /// # struct Sound;
    /// # impl clocked::Clock for Sound {}
    /// use circuits::{On, numbers::Circuit};
    /// Circuit::<On<Sound, ([f32; 8], [f32; 4]), f32>>::new("p", (("a", "b"), "out"), |_, (a, b)| (a + b).sum());
    /// ```
    ///
    /// Nor two clocks:
    ///
    /// ```compile_fail,E0277
    /// # struct Sound;
    /// # struct Frame;
    /// # impl clocked::Clock for Sound {}
    /// # impl clocked::Clock for Frame {}
    /// use circuits::{On, numbers::Circuit};
    /// Circuit::<(On<Sound, f32, f32>, On<Frame, f32, ()>)>::new(
    ///     "p",
    ///     (("a", "out"), ("b", ())),
    ///     |_, (a, b)| (a + b, ()),
    /// );
    /// ```
    ///
    /// A truth is not a number:
    ///
    /// ```compile_fail,E0369
    /// # struct Sound;
    /// # impl clocked::Clock for Sound {}
    /// use circuits::{On, numbers::Circuit};
    /// Circuit::<On<Sound, f32, f32>>::new("p", ("a", "out"), |_, a| a.above(0.0) + a.above(1.0));
    /// ```
    ///
    /// And a loop goes through a delay, because only `feedback` names what comes later:
    ///
    /// ```compile_fail,E0425
    /// # struct Sound;
    /// # impl clocked::Clock for Sound {}
    /// use circuits::{On, numbers::Circuit};
    /// Circuit::<On<Sound, f32, f32>>::new("p", ("a", "out"), |_, a| { let sum = sum + a; sum });
    /// ```
    #[expect(
        clippy::needless_pass_by_value,
        reason = "a caller writes the names here"
    )]
    pub fn new(
        name: &str,
        names: F::Names,
        body: impl for<'p> FnOnce(Sheet<'p, S>, F::Inputs<'p>) -> F::Outputs<'p>,
    ) -> Self {
        let table = RefCell::new(Table {
            nodes: vec![],
            names: vec![],
        });
        let mut outputs = vec![];
        let sheet = Sheet::new(&table);
        let (inputs, into) = F::inputs(&names, sheet);
        let from = F::outputs(&names, &body(sheet, inputs), &mut outputs);
        Circuit {
            name: name.to_owned(),
            table: table.into_inner(),
            outputs,
            ports: (into, from),
        }
    }

    /// The layers, each after its parts.
    pub fn layers(&self) -> impl Iterator<Item = (Id, &Node<S>)> {
        self.table
            .nodes
            .iter()
            .enumerate()
            .map(|(at, node)| (Id(at), node))
    }

    #[must_use]
    pub fn layer(&self, id: Id) -> &Node<S> {
        self.table.node(id)
    }

    /// Each input, with each of its names, in the order in which they got the names: the input that
    /// [`restart`](Circuit::restart) adds comes last.
    pub fn inputs(&self) -> impl Iterator<Item = (Id, &str)> {
        named(&self.table.names).filter(|(id, _)| self.table.is_input(*id))
    }

    /// The layer that comes out at each output, in the order of the outputs. Two of them may be one layer.
    pub fn outputs(&self) -> impl Iterator<Item = (Id, &str)> {
        named(&self.outputs)
    }
}

fn named(names: &[(Id, String)]) -> impl Iterator<Item = (Id, &str)> {
    names.iter().map(|(id, name)| (*id, name.as_str()))
}

/// A circuit has more than one clock.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct TwoClocks;

impl fmt::Display for TwoClocks {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the circuit has more than one clock, and starting again does not reach what a crossing holds")
    }
}

impl std::error::Error for TwoClocks {}

impl<S: Set, C: Clock, I: Values<S>, O: Values<S>> Circuit<S, On<C, I, O>> {
    /// The circuit started again by its new first input: at each tick, what a new one gives that hears its inputs from the
    /// last tick where that input held. It has `if again then x else delay x a` for each `delay x a`.
    ///
    /// # Errors
    /// A circuit with a layer on a second clock.
    #[expect(
        clippy::type_complexity,
        reason = "the first input is new, and the rest is the circuit's"
    )]
    pub fn restart(&self, again: &str) -> Result<Circuit<S, On<C, (bool, I), O>>, TwoClocks> {
        let clock = ClockName::of::<C>();
        if self.table.nodes.iter().any(|node| node.clock != clock) {
            return Err(TwoClocks);
        }
        let new: Vec<Id> = self
            .table
            .nodes
            .iter()
            .scan(0, |last, node| {
                *last += S::started(node.layer.clone(), At::new(Id(0)), 0).len();
                Some(Id(*last))
            })
            .collect();
        let new = |id: Id| new[id.0];
        let input = At::new(Id(0));
        let mut nodes = vec![Node {
            clock,
            places: 1,
            layer: S::truth(Layer::Input),
        }];
        for node in &self.table.nodes {
            let layers = S::started(S::moved(&node.layer, &new), input, nodes.len());
            nodes.extend(layers.into_iter().map(|layer| Node { layer, ..*node }));
        }
        let renamed = |names: &[(Id, String)]| -> Vec<(Id, String)> {
            names
                .iter()
                .map(|(id, name)| (new(*id), name.clone()))
                .collect()
        };
        // The last, so that the names of the circuit stay when `again` is one of them.
        let mut names = renamed(&self.table.names);
        names.push((input.id(), again.to_owned()));
        let (inputs, outputs) = &self.ports;
        Ok(Circuit {
            name: self.name.clone(),
            table: Table { nodes, names },
            outputs: renamed(&self.outputs),
            ports: ((input, I::moved(inputs, &new)), O::moved(outputs, &new)),
        })
    }
}

/// What goes in or out of a circuit at a tick: a value of a kind of `S`, an array of these, or a tuple.
pub trait Values<S: Set>: Sized {
    /// A name for each, as the text says it.
    type Names;
    /// The signals of these values.
    type Signals<'p, C: Clock>;
    /// Where the table holds them.
    #[doc(hidden)]
    type Ports;

    #[doc(hidden)]
    fn inputs<'p, C: Clock>(names: &Self::Names, sheet: Sheet<'p, S>) -> Self::Signals<'p, C>;
    #[doc(hidden)]
    fn ports<C: Clock>(signals: &Self::Signals<'_, C>) -> Self::Ports;
    #[doc(hidden)]
    fn named(ports: &Self::Ports, names: &Self::Names, to: &mut Vec<(Id, String)>);
    #[doc(hidden)]
    fn moved(ports: &Self::Ports, new: &dyn Fn(Id) -> Id) -> Self::Ports;
    #[doc(hidden)]
    fn put(self, ports: &Self::Ports, store: &mut Store<S>);
    #[doc(hidden)]
    fn get(ports: &Self::Ports, store: &Store<S>) -> Self;
}

impl<S: Set, K: Kind<S>, const N: usize> Values<S> for [K; N] {
    type Names = &'static str;
    type Signals<'p, C: Clock> = Signal<'p, S, C, K, N>;
    type Ports = At<K>;

    fn inputs<'p, C: Clock>(name: &&'static str, sheet: Sheet<'p, S>) -> Signal<'p, S, C, K, N> {
        sheet.input(name)
    }

    fn ports<C: Clock>(signal: &Signal<'_, S, C, K, N>) -> At<K> {
        signal.at()
    }

    fn named(at: &At<K>, name: &&'static str, to: &mut Vec<(Id, String)>) {
        to.push((at.id(), (*name).to_owned()));
    }

    fn moved(at: &At<K>, new: &dyn Fn(Id) -> Id) -> At<K> {
        At::new(new(at.id()))
    }

    fn put(self, at: &At<K>, store: &mut Store<S>) {
        store.row_mut(*at).clone_from_slice(&self);
    }

    fn get(at: &At<K>, store: &Store<S>) -> Self {
        std::array::from_fn(|place| store.row(*at)[place].clone())
    }
}

/// A plain value is an array of one place. Each kind has an implementation of its own, because Rust would not believe that an
/// array is no kind.
#[doc(hidden)]
#[macro_export]
macro_rules! plain_value {
    ([$($set:ident)?] $of:ty, $kind:ty) => {
        impl$(<$set: $crate::Set>)? $crate::Values<$of> for $kind {
            type Names = &'static str;
            type Signals<'p, C: $crate::parts::Clock> = $crate::Signal<'p, $of, C, $kind>;
            type Ports = $crate::At<$kind>;

            fn inputs<'p, C: $crate::parts::Clock>(
                name: &&'static str,
                sheet: $crate::Sheet<'p, $of>,
            ) -> Self::Signals<'p, C> {
                <[$kind; 1]>::inputs(name, sheet)
            }

            fn ports<C: $crate::parts::Clock>(signal: &Self::Signals<'_, C>) -> Self::Ports {
                <[$kind; 1]>::ports(signal)
            }

            fn named(
                at: &Self::Ports,
                name: &&'static str,
                to: &mut Vec<($crate::Id, String)>,
            ) {
                <[$kind; 1] as $crate::Values<$of>>::named(at, name, to);
            }

            fn moved(at: &Self::Ports, new: &dyn Fn($crate::Id) -> $crate::Id) -> Self::Ports {
                <[$kind; 1] as $crate::Values<$of>>::moved(at, new)
            }

            fn put(self, at: &Self::Ports, store: &mut $crate::parts::Store<$of>) {
                [self].put(at, store);
            }

            fn get(at: &Self::Ports, store: &$crate::parts::Store<$of>) -> Self {
                let [value] = <[$kind; 1]>::get(at, store);
                value
            }
        }
    };
}
plain_value!([S] S, bool);

macro_rules! values {
    ($($value:ident $at:tt),*) => {
        #[allow(clippy::unused_unit, reason = "the empty tuple is one of these")]
        impl<S: Set, $($value: Values<S>),*> Values<S> for ($($value,)*) {
            type Names = ($($value::Names,)*);
            type Signals<'p, C: Clock> = ($($value::Signals<'p, C>,)*);
            type Ports = ($($value::Ports,)*);

            fn inputs<'p, C: Clock>(_names: &Self::Names, _sheet: Sheet<'p, S>) -> Self::Signals<'p, C> {
                ($($value::inputs(&_names.$at, _sheet),)*)
            }

            fn ports<C: Clock>(_signals: &Self::Signals<'_, C>) -> Self::Ports {
                ($($value::ports::<C>(&_signals.$at),)*)
            }

            fn named(_ports: &Self::Ports, _names: &Self::Names, _to: &mut Vec<(Id, String)>) {
                $($value::named(&_ports.$at, &_names.$at, _to);)*
            }

            fn moved(_ports: &Self::Ports, _new: &dyn Fn(Id) -> Id) -> Self::Ports {
                ($($value::moved(&_ports.$at, _new),)*)
            }

            fn put(self, _ports: &Self::Ports, _store: &mut Store<S>) {
                $(self.$at.put(&_ports.$at, _store);)*
            }

            fn get(_ports: &Self::Ports, _store: &Store<S>) -> Self {
                ($($value::get(&_ports.$at, _store),)*)
            }
        }
    };
}
values!();
values!(A 0, B 1);
values!(A 0, B 1, D 2);
values!(A 0, B 1, D 2, E 3);
values!(A 0, B 1, D 2, E 3, G 4);
values!(A 0, B 1, D 2, E 3, G 4, H 5);
values!(A 0, B 1, D 2, E 3, G 4, H 5, J 6);
values!(A 0, B 1, D 2, E 3, G 4, H 5, J 6, L 7);

/// At each tick of `C`, `I` goes in and `O` comes out.
pub struct On<C, I, O>(PhantomData<fn(C, I) -> O>);

/// What goes in and out of a circuit: [`On`], or a pair of these for a circuit on two clocks.
pub trait Faces<S: Set> {
    /// Names for the inputs and for the outputs.
    type Names;
    type Inputs<'p>;
    type Outputs<'p>;
    #[doc(hidden)]
    type Into;
    #[doc(hidden)]
    type From;

    /// The clock that the text does not say: that of the first face.
    #[doc(hidden)]
    fn clock() -> ClockName;
    #[doc(hidden)]
    fn inputs<'p>(names: &Self::Names, sheet: Sheet<'p, S>) -> (Self::Inputs<'p>, Self::Into);
    #[doc(hidden)]
    fn outputs(
        names: &Self::Names,
        outputs: &Self::Outputs<'_>,
        to: &mut Vec<(Id, String)>,
    ) -> Self::From;
}

impl<S: Set, C: Clock, I: Values<S>, O: Values<S>> Faces<S> for On<C, I, O> {
    type Names = (I::Names, O::Names);
    type Inputs<'p> = I::Signals<'p, C>;
    type Outputs<'p> = O::Signals<'p, C>;
    type Into = I::Ports;
    type From = O::Ports;

    fn clock() -> ClockName {
        ClockName::of::<C>()
    }

    fn inputs<'p>((names, _): &Self::Names, sheet: Sheet<'p, S>) -> (Self::Inputs<'p>, I::Ports) {
        let signals = I::inputs::<C>(names, sheet);
        let ports = I::ports::<C>(&signals);
        (signals, ports)
    }

    fn outputs(
        (_, names): &Self::Names,
        outputs: &Self::Outputs<'_>,
        to: &mut Vec<(Id, String)>,
    ) -> O::Ports {
        let ports = O::ports::<C>(outputs);
        O::named(&ports, names, to);
        ports
    }
}

impl<S: Set, F: Faces<S>, G: Faces<S>> Faces<S> for (F, G) {
    type Names = (F::Names, G::Names);
    type Inputs<'p> = (F::Inputs<'p>, G::Inputs<'p>);
    type Outputs<'p> = (F::Outputs<'p>, G::Outputs<'p>);
    type Into = (F::Into, G::Into);
    type From = (F::From, G::From);

    fn clock() -> ClockName {
        F::clock()
    }

    fn inputs<'p>(names: &Self::Names, sheet: Sheet<'p, S>) -> (Self::Inputs<'p>, Self::Into) {
        let (one, into_one) = F::inputs(&names.0, sheet);
        let (two, into_two) = G::inputs(&names.1, sheet);
        ((one, two), (into_one, into_two))
    }

    fn outputs(
        names: &Self::Names,
        outputs: &Self::Outputs<'_>,
        to: &mut Vec<(Id, String)>,
    ) -> Self::From {
        (
            F::outputs(&names.0, &outputs.0, to),
            G::outputs(&names.1, &outputs.1, to),
        )
    }
}

/// The face of a circuit at the clock `C`. `P` says where in the pair it is; Rust finds it, and refuses a clock that the
/// circuit does not have and one that it has twice.
pub trait Face<S: Set, C, P>: Faces<S> {
    type Input: Values<S>;
    type Output: Values<S>;

    #[doc(hidden)]
    fn into(ports: &Self::Into) -> &<Self::Input as Values<S>>::Ports;
    #[doc(hidden)]
    fn from(ports: &Self::From) -> &<Self::Output as Values<S>>::Ports;
}

#[doc(hidden)]
pub struct Only;
#[doc(hidden)]
pub struct First<P>(PhantomData<P>);
#[doc(hidden)]
pub struct Second<P>(PhantomData<P>);

impl<S: Set, C: Clock, I: Values<S>, O: Values<S>> Face<S, C, Only> for On<C, I, O> {
    type Input = I;
    type Output = O;

    fn into(ports: &I::Ports) -> &I::Ports {
        ports
    }

    fn from(ports: &O::Ports) -> &O::Ports {
        ports
    }
}

macro_rules! face {
    ($side:ident $face:ident $at:tt) => {
        impl<S: Set, C, P, F: Faces<S>, G: Faces<S>> Face<S, C, $side<P>> for (F, G)
        where
            $face: Face<S, C, P>,
        {
            type Input = $face::Input;
            type Output = $face::Output;

            fn into(ports: &Self::Into) -> &<Self::Input as Values<S>>::Ports {
                $face::into(&ports.$at)
            }

            fn from(ports: &Self::From) -> &<Self::Output as Values<S>>::Ports {
                $face::from(&ports.$at)
            }
        }
    };
}
face!(First F 0);
face!(Second G 1);
