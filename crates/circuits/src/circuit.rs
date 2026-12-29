//! A circuit: a table of layers, with names for some of them, and what goes in and out of it on each of its clocks.

use std::any::{TypeId, type_name};
use std::cell::RefCell;
use std::fmt;
use std::marker::PhantomData;

use clocked::Clock;
use clocked::wiring::short;

use crate::layer::{At, Cut, Held, Id, Kept, Kind, Term};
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
#[derive(Clone, Copy, Debug)]
pub struct Node {
    pub clock: ClockName,
    pub places: usize,
    pub layer: Held,
}

#[derive(Default)]
pub struct Table {
    pub nodes: Vec<Node>,
    /// In the order in which they were given. A layer may have several.
    pub names: Vec<(Id, String)>,
}

/// A function from input signals to output signals, as data. `F` says what goes in and out: [`On`] for one clock, and a
/// pair of these for two.
///
/// This is a circuit written down as data, and [`clocked::Circuit`] is the trait of a step written in Rust.
///
/// A layer has only earlier layers of the table as its parts, except through a delay or a crossing, so the order of the
/// table is an order in which a tick can be worked out.
pub struct Circuit<F: Faces> {
    pub(crate) name: String,
    pub(crate) table: Table,
    pub(crate) outputs: Vec<(Id, String)>,
    pub(crate) ports: (F::Into, F::From),
}

impl<F: Faces> Circuit<F> {
    /// The circuit that `body` writes. `names` are for the text: those of the inputs, and those of the outputs.
    ///
    /// ```
    /// use circuits::{Circuit, On, delay};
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
    /// ```compile_fail,E0308
    /// # struct Sound;
    /// # impl clocked::Clock for Sound {}
    /// use circuits::{Circuit, On};
    /// Circuit::<On<Sound, (f32, f64), f32>>::new("p", (("a", "b"), "out"), |_, (a, b)| a + b);
    /// ```
    ///
    /// Nor do two sizes:
    ///
    /// ```compile_fail,E0308
    /// # struct Sound;
    /// # impl clocked::Clock for Sound {}
    /// use circuits::{Circuit, On};
    /// Circuit::<On<Sound, ([f32; 8], [f32; 4]), f32>>::new("p", (("a", "b"), "out"), |_, (a, b)| (a + b).sum());
    /// ```
    ///
    /// Nor two clocks:
    ///
    /// ```compile_fail,E0308
    /// # struct Sound;
    /// # struct Frame;
    /// # impl clocked::Clock for Sound {}
    /// # impl clocked::Clock for Frame {}
    /// use circuits::{Circuit, On};
    /// Circuit::<(On<Sound, f32, f32>, On<Frame, f32, ()>)>::new(
    ///     "p",
    ///     (("a", "out"), ("b", ())),
    ///     |_, (a, b)| (a + b, ()),
    /// );
    /// ```
    ///
    /// A truth is not a number:
    ///
    /// ```compile_fail,E0277
    /// # struct Sound;
    /// # impl clocked::Clock for Sound {}
    /// use circuits::{Circuit, On};
    /// Circuit::<On<Sound, f32, f32>>::new("p", ("a", "out"), |_, a| a.above(0.0) + a.above(1.0));
    /// ```
    ///
    /// And a loop goes through a delay, because only `feedback` names what comes later:
    ///
    /// ```compile_fail,E0425
    /// # struct Sound;
    /// # impl clocked::Clock for Sound {}
    /// use circuits::{Circuit, On};
    /// Circuit::<On<Sound, f32, f32>>::new("p", ("a", "out"), |_, a| { let sum = sum + a; sum });
    /// ```
    #[expect(
        clippy::needless_pass_by_value,
        reason = "a caller writes the names here"
    )]
    pub fn new(
        name: &str,
        names: F::Names,
        body: impl for<'p> FnOnce(Sheet<'p>, F::Inputs<'p>) -> F::Outputs<'p>,
    ) -> Self {
        let table = RefCell::default();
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
    pub fn layers(&self) -> impl Iterator<Item = (Id, &Node)> {
        self.table
            .nodes
            .iter()
            .enumerate()
            .map(|(at, node)| (Id(at), node))
    }

    #[must_use]
    pub fn layer(&self, id: Id) -> &Node {
        &self.table.nodes[id.0]
    }

    /// Each input, with each of its names, in the order in which they got the names: the input that
    /// [`restart`](Circuit::restart) adds comes last.
    pub fn inputs(&self) -> impl Iterator<Item = (Id, &str)> {
        named(&self.table.names).filter(|(id, _)| self.is_input(*id))
    }

    /// The layer that comes out at each output, in the order of the outputs. Two of them may be one layer.
    pub fn outputs(&self) -> impl Iterator<Item = (Id, &str)> {
        named(&self.outputs)
    }

    pub(crate) fn is_input(&self, id: Id) -> bool {
        matches!(self.layer(id).layer.term(), Some(Term::Input))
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

impl<C: Clock, I: Values, O: Values> Circuit<On<C, I, O>> {
    /// The circuit started again by its new first input: at each tick, what a new one gives that hears its inputs from the
    /// last tick where that input held. It has `if again then x else delay x a` for each `delay x a`.
    ///
    /// # Errors
    /// A circuit with a layer on a second clock.
    #[expect(
        clippy::type_complexity,
        reason = "the first input is new, and the rest is the circuit's"
    )]
    pub fn restart(&self, again: &str) -> Result<Circuit<On<C, (bool, I), O>>, TwoClocks> {
        /// `if again then first else (first, and then of)`, in four rows that begin at `row`.
        fn started<K: Kind>(cut: Cut<K>, again: At<bool>, row: usize) -> [Held; 4] {
            let Cut { first, of } = cut;
            [
                K::layer(Term::Is(first)),
                K::layer(Term::Earlier { first, of }),
                bool::layer(Term::Each(again)),
                K::layer(Term::Choose {
                    when: At::new(Id(row + 2)),
                    then: At::new(Id(row)),
                    otherwise: At::new(Id(row + 1)),
                }),
            ]
        }
        let clock = ClockName::of::<C>();
        if self.table.nodes.iter().any(|node| node.clock != clock) {
            return Err(TwoClocks);
        }
        let new: Vec<Id> = self
            .table
            .nodes
            .iter()
            .scan(0, |last, node| {
                *last += if node.layer.kept().is_some() { 4 } else { 1 };
                Some(Id(*last))
            })
            .collect();
        let new = |id: Id| new[id.0];
        let input = At::new(Id(0));
        let mut nodes = vec![Node {
            clock,
            places: 1,
            layer: bool::layer(Term::Input),
        }];
        for node in &self.table.nodes {
            let layer = node.layer.moved(new);
            let layers = match layer.kept() {
                Some(Kept::Narrow(cut)) => started(cut, input, nodes.len()).to_vec(),
                Some(Kept::Wide(cut)) => started(cut, input, nodes.len()).to_vec(),
                Some(Kept::Truth(cut)) => started(cut, input, nodes.len()).to_vec(),
                None => vec![layer],
            };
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

/// What goes in or out of a circuit at a tick: a number, a truth, an array of one of these, or a tuple.
pub trait Values: Sized {
    /// A name for each, as the text says it.
    type Names;
    /// The signals of these values.
    type Signals<'p, C: Clock>;
    /// Where the table holds them.
    #[doc(hidden)]
    type Ports;

    #[doc(hidden)]
    fn inputs<'p, C: Clock>(names: &Self::Names, sheet: Sheet<'p>) -> Self::Signals<'p, C>;
    #[doc(hidden)]
    fn ports<C: Clock>(signals: &Self::Signals<'_, C>) -> Self::Ports;
    #[doc(hidden)]
    fn named(ports: &Self::Ports, names: &Self::Names, to: &mut Vec<(Id, String)>);
    #[doc(hidden)]
    fn moved(ports: &Self::Ports, new: &dyn Fn(Id) -> Id) -> Self::Ports;
    #[doc(hidden)]
    fn put(self, ports: &Self::Ports, store: &mut Store);
    #[doc(hidden)]
    fn get(ports: &Self::Ports, store: &Store) -> Self;
}

impl<K: Kind, const N: usize> Values for [K; N] {
    type Names = &'static str;
    type Signals<'p, C: Clock> = Signal<'p, C, K, N>;
    type Ports = At<K>;

    fn inputs<'p, C: Clock>(name: &&'static str, sheet: Sheet<'p>) -> Signal<'p, C, K, N> {
        sheet.input(name)
    }

    fn ports<C: Clock>(signal: &Signal<'_, C, K, N>) -> At<K> {
        signal.at()
    }

    fn named(at: &At<K>, name: &&'static str, to: &mut Vec<(Id, String)>) {
        to.push((at.id(), (*name).to_owned()));
    }

    fn moved(at: &At<K>, new: &dyn Fn(Id) -> Id) -> At<K> {
        At::new(new(at.id()))
    }

    fn put(self, at: &At<K>, store: &mut Store) {
        for (place, value) in self.into_iter().enumerate() {
            store.set(*at, place, value);
        }
    }

    fn get(at: &At<K>, store: &Store) -> Self {
        std::array::from_fn(|place| store.get(*at, place))
    }
}

/// A plain value is an array of one place.
impl<K: Kind> Values for K {
    type Names = &'static str;
    type Signals<'p, C: Clock> = Signal<'p, C, K>;
    type Ports = At<K>;

    fn inputs<'p, C: Clock>(name: &&'static str, sheet: Sheet<'p>) -> Signal<'p, C, K> {
        <[K; 1]>::inputs(name, sheet)
    }

    fn ports<C: Clock>(signal: &Signal<'_, C, K>) -> At<K> {
        <[K; 1]>::ports(signal)
    }

    fn named(at: &At<K>, name: &&'static str, to: &mut Vec<(Id, String)>) {
        <[K; 1]>::named(at, name, to);
    }

    fn moved(at: &At<K>, new: &dyn Fn(Id) -> Id) -> At<K> {
        <[K; 1]>::moved(at, new)
    }

    fn put(self, at: &At<K>, store: &mut Store) {
        [self].put(at, store);
    }

    fn get(at: &At<K>, store: &Store) -> Self {
        let [value] = <[K; 1]>::get(at, store);
        value
    }
}

macro_rules! values {
    ($($value:ident $at:tt),*) => {
        #[allow(clippy::unused_unit, reason = "the empty tuple is one of these")]
        impl<$($value: Values),*> Values for ($($value,)*) {
            type Names = ($($value::Names,)*);
            type Signals<'p, C: Clock> = ($($value::Signals<'p, C>,)*);
            type Ports = ($($value::Ports,)*);

            fn inputs<'p, C: Clock>(_names: &Self::Names, _sheet: Sheet<'p>) -> Self::Signals<'p, C> {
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

            fn put(self, _ports: &Self::Ports, _store: &mut Store) {
                $(self.$at.put(&_ports.$at, _store);)*
            }

            fn get(_ports: &Self::Ports, _store: &Store) -> Self {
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
pub trait Faces {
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
    fn inputs<'p>(names: &Self::Names, sheet: Sheet<'p>) -> (Self::Inputs<'p>, Self::Into);
    #[doc(hidden)]
    fn outputs(
        names: &Self::Names,
        outputs: &Self::Outputs<'_>,
        to: &mut Vec<(Id, String)>,
    ) -> Self::From;
}

impl<C: Clock, I: Values, O: Values> Faces for On<C, I, O> {
    type Names = (I::Names, O::Names);
    type Inputs<'p> = I::Signals<'p, C>;
    type Outputs<'p> = O::Signals<'p, C>;
    type Into = I::Ports;
    type From = O::Ports;

    fn clock() -> ClockName {
        ClockName::of::<C>()
    }

    fn inputs<'p>((names, _): &Self::Names, sheet: Sheet<'p>) -> (Self::Inputs<'p>, I::Ports) {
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

impl<F: Faces, G: Faces> Faces for (F, G) {
    type Names = (F::Names, G::Names);
    type Inputs<'p> = (F::Inputs<'p>, G::Inputs<'p>);
    type Outputs<'p> = (F::Outputs<'p>, G::Outputs<'p>);
    type Into = (F::Into, G::Into);
    type From = (F::From, G::From);

    fn clock() -> ClockName {
        F::clock()
    }

    fn inputs<'p>(names: &Self::Names, sheet: Sheet<'p>) -> (Self::Inputs<'p>, Self::Into) {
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
pub trait Face<C, P>: Faces {
    type Input: Values;
    type Output: Values;

    #[doc(hidden)]
    fn into(ports: &Self::Into) -> &<Self::Input as Values>::Ports;
    #[doc(hidden)]
    fn from(ports: &Self::From) -> &<Self::Output as Values>::Ports;
}

#[doc(hidden)]
pub struct Here;
#[doc(hidden)]
pub struct First<P>(PhantomData<P>);
#[doc(hidden)]
pub struct Second<P>(PhantomData<P>);

impl<C: Clock, I: Values, O: Values> Face<C, Here> for On<C, I, O> {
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
        impl<C, P, F: Faces, G: Faces> Face<C, $side<P>> for (F, G)
        where
            $face: Face<C, P>,
        {
            type Input = $face::Input;
            type Output = $face::Output;

            fn into(ports: &Self::Into) -> &<Self::Input as Values>::Ports {
                $face::into(&ports.$at)
            }

            fn from(ports: &Self::From) -> &<Self::Output as Values>::Ports {
                $face::from(&ports.$at)
            }
        }
    };
}
face!(First F 0);
face!(Second G 1);
