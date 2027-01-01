//! A circuit: a table of layers, with names for some of them, and what goes in and out of it on each of its clocks.

use std::any::{TypeId, type_name};
use std::cell::Cell;
use std::cell::RefCell;
use std::marker::PhantomData;
use std::ops::Deref;
use std::sync::Arc;

use clocked::Clock;
use clocked::wiring::short;

use crate::layer::{At, Id, Shape, To, listed};
use crate::set::{Kind, Set};
use crate::signal::{Sheet, Signal, Source};
use crate::spans::Lengths;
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
    pub(crate) fn shape(&self) -> Shape<'_> {
        S::shape(&self.layer)
    }

    pub(crate) fn is_cut(&self) -> bool {
        matches!(self.shape(), Shape::Earlier(_))
    }

    /// The node of a table in which each part stands where `to` puts it.
    pub(crate) fn moved(&self, to: &dyn Fn(Id) -> Id) -> Self {
        Node {
            layer: S::moved(&self.layer, &To(&|part, _| to(part))),
            ..*self
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Table<S: Set> {
    pub nodes: Vec<Node<S>>,
    /// In the order in which they were given. A layer may have several.
    pub names: Vec<(Id, String)>,
    pub calls: Vec<Call<S>>,
}

/// A call of a definition. It has its definition, which was finished before the call was written, so no definition calls
/// itself. The layers that are its outputs stand next to each other in the table, in the order of the outputs.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Call<S: Set> {
    pub definition: Arc<Definition<S>>,
    /// How many copies of the definition it is. The rows of an input and of an output have as many times the places of that
    /// port, first those of the first copy.
    pub places: usize,
    /// How many layers stand before it. Its outputs come next, when it has some.
    pub(crate) first: usize,
    /// The layer that each input of the definition hears.
    pub inputs: Vec<Id>,
}

impl<S: Set> Call<S> {
    /// The layer of the caller that is each output of the definition, in their order.
    pub fn outputs(&self) -> impl Iterator<Item = Id> {
        (self.first..).map(Id).take(self.definition.outputs.len())
    }
}

impl<S: Set> Table<S> {
    pub fn new() -> Self {
        Table {
            nodes: vec![],
            names: vec![],
            calls: vec![],
        }
    }

    pub fn node(&self, id: Id) -> &Node<S> {
        &self.nodes[id.0]
    }

    pub fn is_input(&self, id: Id) -> bool {
        matches!(self.node(id).shape(), Shape::Input)
    }

    /// The layers that `id` has as its parts, one for each place where it has one. An output of a call has what the call
    /// hears.
    pub fn parts(&self, id: Id) -> Vec<Id> {
        self.hears(id).into_iter().map(|(part, _)| part).collect()
    }

    /// The [parts](Self::parts) of a layer, each with the runs in which it is heard, when a place of the layer hears others
    /// than its own.
    pub fn hears(&self, id: Id) -> Vec<(Id, Option<Lengths>)> {
        let layer = &self.node(id).layer;
        match S::shape(layer) {
            Shape::Output { call, output: _ } => {
                let inputs = self.calls[call].inputs.iter();
                inputs.map(|input| (*input, None)).collect()
            }
            Shape::Is
            | Shape::Input
            | Shape::Choose { .. }
            | Shape::Earlier(_)
            | Shape::Each(..)
            | Shape::Operation => listed(|list| {
                S::moved(
                    layer,
                    &To(&|part, runs| {
                        list((part, runs.filter(|runs| !runs.are_single()).cloned()));
                        part
                    }),
                );
            }),
        }
    }
}

/// What a circuit is without the types of what goes in and out: a table with a name, inputs and outputs. The inputs are its
/// first layers, in their order. A [`Circuit`] is one, and behind each of its [calls](Definition::calls) stands one, so a
/// reading of a circuit that goes on into what it calls is one function of a definition.
///
/// ```
/// use circuits::{Definition, On, numbers::{Circuit, Numbers}};
/// struct Sound;
/// impl clocked::Clock for Sound {}
///
/// let louder = Circuit::<On<Sound, f32, f32>>::new("louder", ("x", "out"), |_, x| x * 2.0);
/// let both = Circuit::<On<Sound, (f32, f32), f32>>::new("both", (("a", "b"), "out"), |p, (a, b)| {
///     let mix = (a + b).named("mix");
///     p.call(&louder, mix)
/// });
/// fn outline(definition: &Definition<Numbers>) -> String {
///     let names: Vec<_> = definition.names().into_values().collect();
///     let calls: Vec<_> = definition.calls().iter().map(|call| outline(&call.definition)).collect();
///     format!("{}: {} [{}]", definition.name(), names.join(" "), calls.join(", "))
/// }
/// assert_eq!(outline(&both), "both: a b mix out [louder: x out []]");
///
/// let [call] = both.calls() else { panic!() };
/// assert_eq!(both.names()[&call.inputs[0]], "mix");
/// assert_eq!(call.outputs().next(), both.outputs().next().map(|(out, _)| out));
/// assert_eq!(call.definition.equations(), "louder(x) -> out\n  out = x * 2\n");
/// ```
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Definition<S: Set> {
    pub(crate) name: String,
    /// The clock that its text does not say.
    pub(crate) home: ClockName,
    pub(crate) table: Table<S>,
    pub(crate) outputs: Vec<(Id, String)>,
}

/// A function from input signals to output signals, as data, over the operations of the set `S`. For numbers it is
/// [`numbers::Circuit`](crate::numbers::Circuit), which says the set already. `F` says what goes in and out: [`On`] for
/// one clock, and a pair of these for two.
///
/// This is a circuit written down as data, and [`clocked::Circuit`] is the trait of a step written in Rust.
///
/// A layer has only earlier layers of the table as its parts, except through a delay or a crossing, so the order of the
/// table is an order in which a tick can be worked out.
///
/// It derefs to its [`Definition`], where its name, layers, calls, names and delays are asked.
pub struct Circuit<S: Set, F: Faces<S>> {
    pub(crate) definition: Arc<Definition<S>>,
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
        let table = RefCell::new(Table::new());
        let mut outputs = vec![];
        let sheet = Sheet::new(&table);
        let (inputs, into) = F::inputs(&names, sheet);
        let from = F::outputs(&names, &body(sheet, inputs), &mut outputs);
        let definition = Definition {
            name: name.to_owned(),
            home: F::clock(),
            table: table.into_inner(),
            outputs,
        };
        Circuit {
            definition: Arc::new(definition),
            ports: (into, from),
        }
    }
}

impl<S: Set, F: Faces<S>> Clone for Circuit<S, F> {
    fn clone(&self) -> Self {
        Circuit {
            definition: self.definition.clone(),
            ports: F::moved(&self.ports.0, &self.ports.1, &|id| id),
        }
    }
}

impl<S: Set, F: Faces<S>> Deref for Circuit<S, F> {
    type Target = Definition<S>;

    fn deref(&self) -> &Definition<S> {
        &self.definition
    }
}

impl<S: Set, C: Clock, I: Values<S>, O: Values<S>> Circuit<S, On<C, I, O>> {
    /// The definition that a call of this circuit has. Its outputs are those of `O`, without those that
    /// [`opened`](Circuit::opened) added after them, so a call gives what its type says.
    pub(crate) fn called(&self) -> Arc<Definition<S>> {
        let ports = Cell::new(0);
        O::moved(&self.ports.1, &|id| {
            ports.set(ports.get() + 1);
            id
        });
        let mut definition = self.definition.clone();
        if definition.outputs.len() > ports.get() {
            Arc::make_mut(&mut definition).outputs.truncate(ports.get());
        }
        definition
    }
}

impl<S: Set> Definition<S> {
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The layers, each after its parts.
    pub fn layers(&self) -> impl Iterator<Item = (Id, &Node<S>)> {
        let nodes = self.table.nodes.iter().enumerate();
        nodes.map(|(at, node)| (Id(at), node))
    }

    #[must_use]
    pub fn layer(&self, id: Id) -> &Node<S> {
        self.table.node(id)
    }

    /// The layers that `id` has as its parts, one for each place where it has one. An output of a call has what the call
    /// hears.
    #[must_use]
    pub fn parts(&self, id: Id) -> Vec<Id> {
        self.table.parts(id)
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

    /// The calls, in the order in which they were written.
    #[must_use]
    pub fn calls(&self) -> &[Call<S>] {
        &self.table.calls
    }
}

fn named(names: &[(Id, String)]) -> impl Iterator<Item = (Id, &str)> {
    names.iter().map(|(id, name)| (*id, name.as_str()))
}

/// What goes in or out of a circuit at a tick: a value of a kind of `S`, an array of these, or a tuple.
pub trait Values<S: Set>: Sized {
    /// A name for each, as the text says it.
    type Names;
    /// The signals of these values.
    type Signals<'p, C: Clock>: Copy;
    /// Where the table holds them.
    #[doc(hidden)]
    type Ports;

    #[doc(hidden)]
    fn signals<C: Clock>(sheet: Sheet<'_, S>, from: Source) -> Self::Signals<'_, C>;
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

/// [`Values`] that each have one place: a plain value, `[K; 1]` and a tuple of those. [`Sheet::call_each`] uses a definition of
/// them at `N` places.
pub trait Single<S: Set>: Values<S> {
    /// The signals of these values in each of `N` places.
    type Each<'p, C: Clock, const N: usize>: Copy;

    #[doc(hidden)]
    fn brought<C: Clock, const N: usize>(sheet: Sheet<'_, S>, from: Source)
    -> Self::Each<'_, C, N>;
    #[doc(hidden)]
    fn given<C: Clock, const N: usize>(signals: &Self::Each<'_, C, N>) -> Self::Ports;
}

impl<S: Set, K: Kind<S>, const N: usize> Values<S> for [K; N] {
    type Names = &'static str;
    type Signals<'p, C: Clock> = Signal<'p, S, C, K, N>;
    type Ports = At<K>;

    fn signals<C: Clock>(sheet: Sheet<'_, S>, from: Source) -> Signal<'_, S, C, K, N> {
        sheet.brought(from)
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
        std::array::from_fn(|place| store.row(at)[place].clone())
    }
}

impl<S: Set, K: Kind<S>> Single<S> for [K; 1] {
    type Each<'p, C: Clock, const N: usize> = Signal<'p, S, C, K, N>;

    fn brought<C: Clock, const N: usize>(
        sheet: Sheet<'_, S>,
        from: Source,
    ) -> Signal<'_, S, C, K, N> {
        sheet.brought(from)
    }

    fn given<C: Clock, const N: usize>(signal: &Signal<'_, S, C, K, N>) -> At<K> {
        signal.at()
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

            fn signals<C: $crate::parts::Clock>(
                sheet: $crate::Sheet<'_, $of>,
                from: $crate::parts::Source,
            ) -> Self::Signals<'_, C> {
                <[$kind; 1]>::signals(sheet, from)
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

        impl$(<$set: $crate::Set>)? $crate::Single<$of> for $kind {
            type Each<'p, C: $crate::parts::Clock, const N: usize> =
                $crate::Signal<'p, $of, C, $kind, N>;

            fn brought<C: $crate::parts::Clock, const N: usize>(
                sheet: $crate::Sheet<'_, $of>,
                from: $crate::parts::Source,
            ) -> Self::Each<'_, C, N> {
                <[$kind; 1] as $crate::Single<$of>>::brought(sheet, from)
            }

            fn given<C: $crate::parts::Clock, const N: usize>(
                signal: &Self::Each<'_, C, N>,
            ) -> Self::Ports {
                <[$kind; 1] as $crate::Single<$of>>::given(signal)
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

            fn signals<C: Clock>(_sheet: Sheet<'_, S>, _from: Source) -> Self::Signals<'_, C> {
                ($($value::signals(_sheet, _from),)*)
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

        #[allow(clippy::unused_unit, reason = "the empty tuple is one of these")]
        impl<S: Set, $($value: Single<S>),*> Single<S> for ($($value,)*) {
            type Each<'p, C: Clock, const N: usize> = ($($value::Each<'p, C, N>,)*);

            fn brought<C: Clock, const N: usize>(
                _sheet: Sheet<'_, S>,
                _from: Source,
            ) -> Self::Each<'_, C, N> {
                ($($value::brought(_sheet, _from),)*)
            }

            fn given<C: Clock, const N: usize>(_signals: &Self::Each<'_, C, N>) -> Self::Ports {
                ($($value::given::<C, N>(&_signals.$at),)*)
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
    fn clocks() -> Vec<ClockName>;
    #[doc(hidden)]
    fn inputs<'p>(names: &Self::Names, sheet: Sheet<'p, S>) -> (Self::Inputs<'p>, Self::Into);
    #[doc(hidden)]
    fn outputs(
        names: &Self::Names,
        outputs: &Self::Outputs<'_>,
        to: &mut Vec<(Id, String)>,
    ) -> Self::From;
    #[doc(hidden)]
    fn moved(
        into: &Self::Into,
        from: &Self::From,
        new: &dyn Fn(Id) -> Id,
    ) -> (Self::Into, Self::From);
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

    fn clocks() -> Vec<ClockName> {
        vec![Self::clock()]
    }

    fn inputs<'p>((names, _): &Self::Names, sheet: Sheet<'p, S>) -> (Self::Inputs<'p>, I::Ports) {
        let signals = I::signals::<C>(sheet, Source::Outside);
        let ports = I::ports::<C>(&signals);
        sheet.named(|to| I::named(&ports, names, to));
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

    fn moved(into: &I::Ports, from: &O::Ports, new: &dyn Fn(Id) -> Id) -> (I::Ports, O::Ports) {
        (I::moved(into, new), O::moved(from, new))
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

    fn clocks() -> Vec<ClockName> {
        [F::clocks(), G::clocks()].concat()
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

    fn moved(
        into: &Self::Into,
        from: &Self::From,
        new: &dyn Fn(Id) -> Id,
    ) -> (Self::Into, Self::From) {
        let (into_one, from_one) = F::moved(&into.0, &from.0, new);
        let (into_two, from_two) = G::moved(&into.1, &from.1, new);
        ((into_one, into_two), (from_one, from_two))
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
