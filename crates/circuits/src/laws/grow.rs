//! Random circuits on two clocks, written with the signals that everybody has. A tape of numbers makes each choice, so a
//! shorter tape with smaller numbers is a smaller circuit.

use std::sync::Arc;

use clocked::Clock;

use super::Row;
use super::meaning::{Value, WorkedOut, constant};
use crate::circuit::{Circuit, Faces, On, Values};
use crate::layer::{All, At, Id, Layer, Shape};
use crate::readings::Counts;
use crate::run;
use crate::set::{Answers, Ask, Kind, Question, Set};
use crate::signal::{Sheet, Signal, choose, latest};
use crate::spans::{Lengths, Spans};
use crate::text::{Constant, Writes};

/// A set with random circuits.
pub trait Grows:
    run::Runs
    + Writes
    + Counts
    + for<'a> Answers<Row<'a, Self>>
    + for<'a> Answers<WorkedOut<'a, Self>>
    + Answers<Value>
    + Answers<Tell>
    + for<'t, 'c> Answers<Changed<'t, 'c>>
{
    type Value: Drawn<Self> + Constant<Self>;
    /// Another kind, which is `bool` for a set with one kind of its own.
    type Other: Drawn<Self> + Constant<Self>;

    /// Puts one more signal on the shelves, with an operation of the set.
    fn operation<'p, C: Clock, const N: usize>(
        shelves: &mut Shelves<'p, Self, C, N>,
        sheet: Sheet<'p, Self>,
        tape: &mut Tape<'_>,
    );
    /// The same, with an operation on each run of places.
    fn across<'p, C: Clock, const MANY: usize, const FEW: usize>(
        few: &mut Shelves<'p, Self, C, FEW>,
        many: &mut Shelves<'p, Self, C, MANY>,
        runs: &Spans<MANY, FEW>,
        sheet: Sheet<'p, Self>,
        tape: &mut Tape<'_>,
    );
}

/// More than the eight lanes of a sum.
pub const PLACES: usize = 11;
/// Fewer than a vector has.
const FEW: usize = 3;
/// Groups of eight without a rest.
const WHOLE: usize = 16;
/// Two rows of `PLACES`.
const DOUBLE: usize = 22;
/// Long enough for runs of more than eight, and for more than one way to cut it into whole eights.
const LONG: usize = 48;
/// Long enough for a loop to go past the runs, for each of `FEW` and for each of `PLACES`.
const RESTING_FEW: usize = 24 * FEW;
const RESTING: usize = 24 * PLACES;

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Sound;
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Frame;
impl Clock for Sound {}
impl Clock for Frame {}

/// What goes in at each tick, and what comes out: one of each kind and size, and one more, so that two of them differ in
/// nothing but which one they are.
pub type Port<S> = (
    [<S as Grows>::Value; 1],
    [<S as Grows>::Other; 1],
    [bool; 1],
    [<S as Grows>::Value; PLACES],
    [<S as Grows>::Other; PLACES],
    [bool; PLACES],
    [<S as Grows>::Value; 1],
);
/// The ports of a definition that is used at many places.
type Single<S> = (
    [<S as Grows>::Value; 1],
    [<S as Grows>::Other; 1],
    [bool; 1],
    [<S as Grows>::Value; 1],
);
type Ports<'p, S, C> = <Port<S> as Values<S>>::Signals<'p, C>;
type Names = (Name, Name, Name, Name, Name, Name, Name);
type Name = &'static str;

/// The layers of `ports`, each with its value in `values`.
pub fn values<S: Grows>(
    ports: &<Port<S> as Values<S>>::Ports,
    values: Port<S>,
) -> Vec<(Id, Vec<S::Layers>)> {
    fn row<S: Set, K: Kind<S>, const N: usize>(row: [K; N]) -> Vec<S::Layers> {
        row.map(|value| K::held(Layer::Is(value))).to_vec()
    }
    let mut layers = vec![];
    Port::<S>::named(ports, &SOUND, &mut layers);
    let (a, b, c, more, others, truths, second) = values;
    let rows = [
        row::<S, _, 1>(a),
        row::<S, _, 1>(b),
        row::<S, _, 1>(c),
        row::<S, _, PLACES>(more),
        row::<S, _, PLACES>(others),
        row::<S, _, PLACES>(truths),
        row::<S, _, 1>(second),
    ];
    layers.into_iter().map(|(id, _)| id).zip(rows).collect()
}

pub type One<S> = On<Sound, Port<S>, Port<S>>;
pub type Two<S> = (On<Sound, Port<S>, Port<S>>, On<Frame, Port<S>, Port<S>>);

/// Numbers that make choices, from the first one again when all are used.
pub struct Tape<'a> {
    choices: &'a [u32],
    at: usize,
}

impl<'a> Tape<'a> {
    pub fn new(choices: &'a [u32]) -> Self {
        Tape { choices, at: 0 }
    }

    pub fn below(&mut self, end: usize) -> usize {
        let choice = self.choices[self.at % self.choices.len()] as usize;
        self.at += 1;
        choice % end
    }

    pub fn value<S: Grows, K: Drawn<S>>(&mut self) -> K {
        match self.below(4) {
            0 => {
                let mut edges = K::edges();
                edges.swap_remove(self.below(edges.len()))
            }
            _ => K::plain(self.below(33)),
        }
    }

    pub fn port<S: Grows>(&mut self) -> Port<S> {
        (
            self.row::<S, _, 1>(),
            self.row::<S, _, 1>(),
            self.row::<S, _, 1>(),
            self.row::<S, _, PLACES>(),
            self.row::<S, _, PLACES>(),
            self.row::<S, _, PLACES>(),
            self.row::<S, _, 1>(),
        )
    }

    /// Runs of one length now and then, and else of any, with runs of one place and of none among them. Some end at whole
    /// eights alone, or at whole pairs.
    fn runs<const MANY: usize, const FEW: usize>(&mut self) -> Spans<MANY, FEW> {
        let grain = [1, 2, 8, 8][self.below(4)];
        self.runs_of(grain)
    }

    /// Runs that end at whole grains, if the places can be cut so.
    fn runs_of<const MANY: usize, const FEW: usize>(&mut self, grain: usize) -> Spans<MANY, FEW> {
        let grain = if MANY.is_multiple_of(grain) { grain } else { 1 };
        let mut lengths = [0; FEW];
        if MANY.is_multiple_of(FEW) && self.below(3) == 0 {
            lengths = [MANY / FEW; FEW];
        } else if FEW > 0 && self.below(4) == 0 {
            // One run has all places.
            lengths[self.below(FEW)] = MANY;
        } else {
            for _ in 0..MANY / grain {
                lengths[self.below(FEW)] += grain;
            }
        }
        // The first is a name of an input too.
        let name = ["a", "key", "string"][self.below(3)];
        Spans::new(name, lengths).expect("each place is counted once")
    }

    fn row<S: Grows, K: Drawn<S>, const N: usize>(&mut self) -> [K; N] {
        std::array::from_fn(|_| self.value())
    }
}

/// The bytes of a value.
pub type Told = Vec<u8>;

/// The value of each of `layers`, which are constants.
pub fn told<S: Grows>(layers: &[S::Layers]) -> Vec<Told> {
    layers.iter().map(|layer| S::answer(layer, Tell)).collect()
}

pub struct Tell;

impl<S: Set> Question<S> for Tell {
    type Answer = Told;
}

impl<S: Grows, K: Drawn<S>> Ask<S, K> for Tell {
    fn ask(self, layer: &Layer<S, K>) -> Told {
        constant(layer).told()
    }
}

/// A kind that the tape can choose a value or a signal of.
pub trait Drawn<S: Grows>: Kind<S> {
    /// What the laws compare, and not by `Kind::same`, which is one of the things they test.
    fn told(&self) -> Told;
    /// The values at which an operation is most likely to be wrong.
    fn edges() -> Vec<Self>;
    /// One of 33 others.
    fn plain(choice: usize) -> Self;
    fn shelf<'a, 'p, C, const N: usize>(
        shelves: &'a mut Shelves<'p, S, C, N>,
    ) -> &'a mut Vec<Signal<'p, S, C, Self, N>>;
    /// A truth that needs `x`.
    fn test<'p, C: Clock, const N: usize>(
        x: Signal<'p, S, C, Self, N>,
        y: Signal<'p, S, C, Self, N>,
    ) -> Signal<'p, S, C, bool, N>;
}

impl<S: Grows> Drawn<S> for bool {
    fn told(&self) -> Told {
        vec![u8::from(*self)]
    }

    fn edges() -> Vec<Self> {
        vec![false, true]
    }

    fn plain(choice: usize) -> Self {
        choice % 2 == 1
    }

    fn shelf<'a, 'p, C, const N: usize>(
        shelves: &'a mut Shelves<'p, S, C, N>,
    ) -> &'a mut Vec<Signal<'p, S, C, Self, N>> {
        &mut shelves.truth
    }

    fn test<'p, C: Clock, const N: usize>(
        x: Signal<'p, S, C, Self, N>,
        _: Signal<'p, S, C, Self, N>,
    ) -> Signal<'p, S, C, bool, N> {
        x
    }
}

/// An operation of a set with another beside it.
pub trait Another {
    /// Another operation on the same parts, or the same one when there is no other.
    fn another(&self) -> Self;
}

impl Another for Lengths {
    /// The first run that can has one place less, and the next one more.
    fn another(&self) -> Self {
        let mut ends = self.ends.to_vec();
        let (_, before) = ends.split_last_mut().expect("there is a run");
        match before.iter_mut().find(|end| **end > 0) {
            Some(end) => *end -= 1,
            None => before.iter_mut().for_each(|end| *end = self.places()),
        }
        Lengths {
            ends: ends.into(),
            ..self.clone()
        }
    }
}

impl<K> Another for All<K> {
    fn another(&self) -> Self {
        At::new(self.id()).all(self.runs().another())
    }
}

/// Puts something else in the place of one of the equations of a circuit itself, 1 time of 4 of a delay or a crossing, and
/// not of the definitions that it calls.
pub fn change<S: Grows, F: Faces<S>>(circuit: &mut Circuit<S, F>, tape: &mut Tape<'_>) {
    let nodes = &mut Arc::make_mut(&mut circuit.definition).table.nodes;
    let mut written: Vec<_> = nodes
        .iter_mut()
        .filter(|node| !matches!(node.shape(), Shape::Input | Shape::Output { .. }))
        .collect();
    if tape.below(4) == 0 && written.iter().any(|node| node.is_cut()) {
        written.retain(|node| node.is_cut());
    }
    if !written.is_empty() {
        let at = tape.below(written.len());
        written[at].layer = S::answer(&written[at].layer, Changed(tape));
    }
}

/// Something else in the place of a layer: a constant, or 3 times of 4 a delay or a crossing that begins with another value,
/// a choice the other way, other runs, and another operation.
pub struct Changed<'t, 'c>(pub &'t mut Tape<'c>);

impl<S: Set> Question<S> for Changed<'_, '_> {
    type Answer = S::Layers;
}

impl<S: Grows, K: Drawn<S>> Ask<S, K> for Changed<'_, '_>
where
    K::Operation: Another,
{
    fn ask(self, layer: &Layer<S, K>) -> S::Layers {
        let Changed(tape) = self;
        if tape.below(4) == 0 {
            return K::held(Layer::Is(tape.value()));
        }
        K::held(match layer {
            Layer::Earlier { first: _, of } => Layer::Earlier {
                first: tape.value(),
                of: *of,
            },
            Layer::Choose {
                when,
                then,
                otherwise,
            } => Layer::Choose {
                when: *when,
                then: *otherwise,
                otherwise: *then,
            },
            Layer::Operation(operation) => Layer::Operation(operation.another()),
            Layer::Each(one, runs) => Layer::Each(*one, runs.another()),
            Layer::Is(_) | Layer::Input => Layer::Is(tape.value()),
            Layer::Output { .. } => unreachable!("an output stays with its call"),
        })
    }
}

/// The signals of one clock and one size that are written so far.
pub struct Shelves<'p, S: Grows, C, const N: usize> {
    pub value: Vec<Signal<'p, S, C, S::Value, N>>,
    pub other: Vec<Signal<'p, S, C, S::Other, N>>,
    pub truth: Vec<Signal<'p, S, C, bool, N>>,
}

pub struct Pool<'p, S: Grows, C> {
    pub one: Shelves<'p, S, C, 1>,
    pub many: Shelves<'p, S, C, PLACES>,
}

pub struct Pools<'p, S: Grows> {
    sound: Pool<'p, S, Sound>,
    frame: Pool<'p, S, Frame>,
}

impl<S: Grows> Pools<'_, S> {
    fn new() -> Self {
        Pools {
            sound: Pool::new(),
            frame: Pool::new(),
        }
    }
}

pub trait Side: Clock {
    type Other: Side;

    fn pool<'a, 'p, S: Grows>(pools: &'a mut Pools<'p, S>) -> &'a mut Pool<'p, S, Self>
    where
        Self: Sized;
}

impl Side for Sound {
    type Other = Frame;

    fn pool<'a, 'p, S: Grows>(pools: &'a mut Pools<'p, S>) -> &'a mut Pool<'p, S, Sound> {
        &mut pools.sound
    }
}

impl Side for Frame {
    type Other = Sound;

    fn pool<'a, 'p, S: Grows>(pools: &'a mut Pools<'p, S>) -> &'a mut Pool<'p, S, Frame> {
        &mut pools.frame
    }
}

impl<'p, S: Grows, C: Clock> Pool<'p, S, C> {
    fn new() -> Self {
        Pool {
            one: Shelves::new(),
            many: Shelves::new(),
        }
    }

    fn put(&mut self, (value, other, truth, values, others, truths, second): Ports<'p, S, C>) {
        self.one.put(value);
        self.one.put(second);
        self.one.put(other);
        self.one.put(truth);
        self.many.put(values);
        self.many.put(others);
        self.many.put(truths);
    }

    /// A constant for each port.
    fn constants(sheet: Sheet<'p, S>, tape: &mut Tape<'_>) -> Ports<'p, S, C> {
        (
            sheet.always(tape.value::<S, _>()),
            sheet.always(tape.value::<S, _>()),
            sheet.always(tape.value::<S, _>()),
            sheet.always(tape.value::<S, _>()),
            sheet.always(tape.value::<S, _>()),
            sheet.always(tape.value::<S, _>()),
            sheet.always(tape.value::<S, _>()),
        )
    }

    /// A signal for each port.
    fn picked(&mut self, sheet: Sheet<'p, S>, tape: &mut Tape<'_>) -> Ports<'p, S, C> {
        (
            self.one.pick(sheet, tape),
            self.one.pick(sheet, tape),
            self.one.pick(sheet, tape),
            self.many.pick(sheet, tape),
            self.many.pick(sheet, tape),
            self.many.pick(sheet, tape),
            self.one.pick(sheet, tape),
        )
    }
}

impl<'p, S: Grows, C: Clock> Shelves<'p, S, C, 1> {
    /// Shelves of `N` places, with one of these signals of each kind in all places.
    fn in_each<const N: usize>(
        &mut self,
        sheet: Sheet<'p, S>,
        tape: &mut Tape<'_>,
    ) -> Shelves<'p, S, C, N> {
        let mut many = Shelves::new();
        many.put(self.pick::<S::Value>(sheet, tape).each());
        many.put(self.pick::<S::Other>(sheet, tape).each());
        many.put(self.pick::<bool>(sheet, tape).each());
        many
    }
}

impl<'p, S: Grows, C: Clock, const N: usize> Shelves<'p, S, C, N> {
    fn new() -> Self {
        Shelves {
            value: vec![],
            other: vec![],
            truth: vec![],
        }
    }

    /// Often one of the last, so that what was just written goes on; now and then a constant.
    pub fn pick<K: Drawn<S>>(
        &mut self,
        sheet: Sheet<'p, S>,
        tape: &mut Tape<'_>,
    ) -> Signal<'p, S, C, K, N> {
        let grown = K::shelf(self);
        let last = grown.len();
        match tape.below(8) {
            0 => sheet.always(tape.value()),
            1 | 2 => grown[tape.below(last)],
            _ => grown[last - 1 - tape.below(last.min(2))],
        }
    }

    pub fn put<K: Drawn<S>>(&mut self, signal: Signal<'p, S, C, K, N>) {
        K::shelf(self).push(signal);
    }

    fn choice<K: Drawn<S>>(&mut self, sheet: Sheet<'p, S>, tape: &mut Tape<'_>) {
        let when = self.pick(sheet, tape);
        let (then, otherwise) = (self.pick::<K>(sheet, tape), self.pick::<K>(sheet, tape));
        self.put(choose(when, then, otherwise));
    }

    /// A choice by a test of `heard`, with operations that only one of its sides hears.
    fn aside(
        &mut self,
        heard: Signal<'p, S, C, S::Value, N>,
        sheet: Sheet<'p, S>,
        tape: &mut Tape<'_>,
    ) {
        let mut inside = Shelves::new();
        inside.put(self.pick::<S::Value>(sheet, tape));
        inside.put(self.pick::<S::Other>(sheet, tape));
        inside.put(self.pick::<bool>(sheet, tape));
        for _ in 0..10 {
            S::operation(&mut inside, sheet, tape);
        }
        let (one, other) = (inside.pick::<S::Value>(sheet, tape), self.pick(sheet, tape));
        let when = S::Value::test(heard, self.pick(sheet, tape));
        self.put(match tape.below(2) {
            0 => choose(when, one, other),
            _ => choose(when, other, one),
        });
    }

    /// One of these signals where a truth holds, or where it does not, and else a constant, often the first of the edges.
    fn or_constant<K: Drawn<S>>(
        &mut self,
        truth: Signal<'p, S, C, bool, N>,
        sheet: Sheet<'p, S>,
        tape: &mut Tape<'_>,
    ) -> Signal<'p, S, C, K, N> {
        let one = self.pick(sheet, tape);
        let constant = sheet.always(match tape.below(6) {
            0 => tape.value(),
            _ => K::edges().swap_remove(0),
        });
        match tape.below(3) {
            0 => choose(truth, constant, one),
            _ => choose(truth, one, constant),
        }
    }

    /// A delay of one of these signals.
    fn held<K: Drawn<S>>(&mut self, sheet: Sheet<'p, S>, tape: &mut Tape<'_>) {
        let now = self.pick::<K>(sheet, tape);
        self.put(latest(tape.value()).of(now));
    }

    /// A signal of the kind `K` that needs `cut` for most tapes, so that the loop comes back to itself.
    fn needs<K: Drawn<S>, L: Drawn<S>>(
        &mut self,
        cut: Signal<'p, S, C, L, N>,
        sheet: Sheet<'p, S>,
        tape: &mut Tape<'_>,
    ) -> Signal<'p, S, C, K, N> {
        let (x, y) = (self.pick(sheet, tape), self.pick(sheet, tape));
        match tape.below(4) {
            0 => x,
            _ => choose(L::test(cut, self.pick(sheet, tape)), x, y),
        }
    }
}

/// How a circuit has the random definitions that it calls. One tape grows the same circuit each way but for that.
#[derive(Clone, Copy)]
pub enum Calls {
    /// The function of Rust that writes a definition writes its equations at each call, and the only calls are those at many
    /// places.
    Copied,
    Kept,
    /// As `Kept`, but this definition has something else in the place of one of its equations, or gives other signals.
    Changed(usize),
}

impl Calls {
    fn changes(self, which: usize) -> bool {
        match self {
            Calls::Changed(changed) => changed == which,
            Calls::Copied | Calls::Kept => false,
        }
    }
}

/// The names of what a random definition gives of one place of each kind.
const SINGLES: [Name; 2] = ["one_f", "one_g"];

/// The names of the random definitions. Each may call those before it, more than once.
pub const DEFINITIONS: [Name; 3] = ["f", "g", "h"];

/// What the definition `which` of a tape gives. The function starts at its own place of the tape, so it writes the same
/// equations at each call.
fn body<'p, S: Grows, C: Side>(
    choices: &[u32],
    (clocks, calls): (usize, Calls),
    which: usize,
    sheet: Sheet<'p, S>,
    inputs: Ports<'p, S, C>,
) -> Ports<'p, S, C> {
    let tape = &mut Tape {
        choices,
        at: 50 * (which + 1),
    };
    let mut pools = Pools::new();
    if clocks > 1 {
        // The definition hears nothing from outside on its other clock, and may hold a crossing from there.
        C::Other::pool(&mut pools).put(Pool::constants(sheet, tape));
    }
    C::pool(&mut pools).put(inputs);
    let mut growth = Growth {
        clocks,
        calls,
        callable: which,
        left: tape.below(8),
        tape,
    };
    growth.steps(growth.left, sheet, &mut pools);
    let pool = C::pool(&mut pools);
    let mut outputs = pool.picked(sheet, growth.tape);
    if calls.changes(which) && gives_another(choices) {
        let (one, many) = (
            S::Value::shelf(&mut pool.one),
            S::Value::shelf(&mut pool.many),
        );
        outputs.0 = one[growth.tape.below(one.len())];
        outputs.3 = many[growth.tape.below(many.len())];
    }
    outputs
}

/// Whether the changed definition gives other signals that it has, its inputs among them, and keeps each of its equations.
fn gives_another(choices: &[u32]) -> bool {
    Tape { choices, at: 6 }.below(3) == 0
}

/// The definition `which` of a tape, on the clock `C`.
pub fn definition<S: Grows, C: Side>(
    choices: &[u32],
    (clocks, calls): (usize, Calls),
    which: usize,
) -> Circuit<S, On<C, Port<S>, Port<S>>> {
    let names = (SOUND, HEARD);
    let mut definition = Circuit::new(DEFINITIONS[which], names, |sheet, inputs| {
        body::<S, C>(choices, (clocks, calls), which, sheet, inputs)
    });
    if calls.changes(which) && !gives_another(choices) {
        change(&mut definition, &mut Tape { choices, at: 7 });
    }
    definition
}

/// How a circuit grows: on one clock, or on two.
struct Growth<'t, 'a> {
    tape: &'t mut Tape<'a>,
    clocks: usize,
    calls: Calls,
    /// How many of the definitions it may call.
    callable: usize,
    /// How many steps it may still take, inside its loops too.
    left: usize,
}

impl<'t, 'c> Growth<'t, 'c> {
    fn new(tape: &'t mut Tape<'c>, clocks: usize, calls: Calls) -> Self {
        Growth {
            clocks,
            calls,
            callable: DEFINITIONS.len(),
            left: tape.below(32),
            tape,
        }
    }

    fn steps<'p, S: Grows>(&mut self, most: usize, sheet: Sheet<'p, S>, pools: &mut Pools<'p, S>) {
        for _ in 0..most {
            if let Some(left) = self.left.checked_sub(1) {
                self.left = left;
                self.step(sheet, pools);
            }
        }
    }

    fn step<'p, S: Grows>(&mut self, sheet: Sheet<'p, S>, pools: &mut Pools<'p, S>) {
        match (self.tape.below(self.clocks), self.tape.below(self.clocks)) {
            (0, 0) => self.on::<S, Sound, Sound>(sheet, pools),
            (0, _) => self.on::<S, Sound, Frame>(sheet, pools),
            (_, 0) => self.on::<S, Frame, Sound>(sheet, pools),
            _ => self.on::<S, Frame, Frame>(sheet, pools),
        }
    }

    /// Something more on the clock `C`. What it takes from an earlier tick comes from `F`, so it is a delay when they are
    /// the same.
    fn on<'p, S: Grows, C: Side, F: Side>(
        &mut self,
        sheet: Sheet<'p, S>,
        pools: &mut Pools<'p, S>,
    ) {
        fn one<'a, 'p, S: Grows, C>(pool: &'a mut Pool<'p, S, C>) -> &'a mut Shelves<'p, S, C, 1> {
            &mut pool.one
        }
        fn many<'a, 'p, S: Grows, C>(
            pool: &'a mut Pool<'p, S, C>,
        ) -> &'a mut Shelves<'p, S, C, PLACES> {
            &mut pool.many
        }
        let calls = if self.callable == 0 { 0 } else { 3 };
        // A definition may be called at many places, and what it has is then as many times more.
        let called = self.callable < DEFINITIONS.len();
        match self.tape.below(13 + calls) {
            0 | 1 => S::operation(&mut C::pool(pools).one, sheet, self.tape),
            3 => S::operation(&mut C::pool(pools).many, sheet, self.tape),
            4 if called => S::operation(&mut C::pool(pools).many, sheet, self.tape),
            4 => {
                let many = &mut C::pool(pools).many;
                let heard = many.pick(sheet, self.tape);
                many.aside(heard, sheet, self.tape);
            }
            5 => {
                let one = &mut C::pool(pools).one;
                match self.tape.below(3) {
                    0 => one.choice::<S::Value>(sheet, self.tape),
                    1 => one.choice::<S::Other>(sheet, self.tape),
                    _ => one.choice::<bool>(sheet, self.tape),
                }
            }
            6 => {
                let pool = C::pool(pools);
                let Pool { one, many } = pool;
                match self.tape.below(5) {
                    0 => many.put(one.pick::<S::Value>(sheet, self.tape).each()),
                    1 => many.put(one.pick::<S::Other>(sheet, self.tape).each()),
                    2 => many.put(one.pick::<bool>(sheet, self.tape).each()),
                    _ => S::across(one, many, &Spans::whole(), sheet, self.tape),
                }
            }
            2 | 7 => match self.tape.below(5) {
                0 => self.earlier::<S, C, F, S::Value, 1>(sheet, pools, one, one),
                1 => self.earlier::<S, C, F, S::Other, 1>(sheet, pools, one, one),
                2 => self.earlier::<S, C, F, bool, 1>(sheet, pools, one, one),
                3 => self.earlier::<S, C, F, S::Value, PLACES>(sheet, pools, many, many),
                _ => self.earlier::<S, C, F, bool, PLACES>(sheet, pools, many, many),
            },
            8..=11 => match self.tape.below(4) {
                0 => self.feedback::<S, C, F, S::Value, S::Value, 1>(sheet, pools, one, one),
                1 => self.feedback::<S, C, F, S::Other, bool, 1>(sheet, pools, one, one),
                2 => self.feedback::<S, C, F, bool, S::Value, 1>(sheet, pools, one, one),
                _ => self.feedback::<S, C, F, S::Value, S::Other, PLACES>(sheet, pools, many, many),
            },
            12 => {
                let pool = C::pool(pools);
                match self.tape.below(8) {
                    0 => self.of_runs::<S, C, PLACES, PLACES>(sheet, pool),
                    1 => self.of_runs::<S, C, DOUBLE, PLACES>(sheet, pool),
                    6 => self.kept_sums::<S, C, LONG, FEW>(sheet, pool),
                    _ if called => self.of_runs::<S, C, PLACES, FEW>(sheet, pool),
                    2 | 3 => self.at_rest::<S, C, RESTING_FEW, FEW>(sheet, pool),
                    4 | 5 => self.at_rest::<S, C, RESTING, PLACES>(sheet, pool),
                    _ => self.of_runs::<S, C, LONG, FEW>(sheet, pool),
                }
            }
            13 | 14 => self.call(sheet, C::pool(pools)),
            _ if called => {
                self.of_size::<S, C, FEW>(sheet, &mut C::pool(pools).one);
            }
            _ => match self.tape.below(5) {
                0 => self.of_size::<S, C, FEW>(sheet, &mut C::pool(pools).one),
                1 => self.of_size::<S, C, WHOLE>(sheet, &mut C::pool(pools).one),
                2 => self.of_size::<S, C, 0>(sheet, &mut C::pool(pools).one),
                _ => self.call_each(sheet, &mut C::pool(pools).many),
            },
        }
    }

    fn call<'p, S: Grows, C: Side>(&mut self, sheet: Sheet<'p, S>, pool: &mut Pool<'p, S, C>) {
        let which = self.tape.below(self.callable);
        let inputs = pool.picked(sheet, self.tape);
        let (choices, how) = (self.tape.choices, (self.clocks, self.calls));
        let heard = self.tape.below(8) > 0;
        match self.calls {
            Calls::Copied => {
                let outputs = body(choices, how, which, sheet, inputs);
                if heard {
                    pool.put(outputs);
                }
            }
            Calls::Kept | Calls::Changed(_) => {
                let called = definition::<S, C>(choices, how, which);
                if heard {
                    pool.put(sheet.call(&called, inputs));
                } else {
                    let names = (SOUND, ());
                    let silent =
                        Circuit::<S, On<C, Port<S>, ()>>::new("silent", names, |sheet, inputs| {
                            sheet.call(&called, inputs);
                        });
                    sheet.call(&silent, inputs);
                }
            }
        }
    }

    /// Signals of two sizes that hear each other in runs, and those of the pool too.
    fn of_runs<'p, S: Grows, C: Side, const MANY: usize, const FEW: usize>(
        &mut self,
        sheet: Sheet<'p, S>,
        pool: &mut Pool<'p, S, C>,
    ) {
        let mut few = pool.one.in_each::<FEW>(sheet, self.tape);
        let mut many = pool.one.in_each::<MANY>(sheet, self.tape);
        self.in_runs(sheet, &mut many, &mut few);
        many.held::<S::Value>(sheet, self.tape);
        few.held::<S::Value>(sheet, self.tape);
        self.in_runs(sheet, &mut many, &mut few);
        for _ in 0..2 {
            S::across(&mut few, &mut many, &self.tape.runs(), sheet, self.tape);
        }
        S::operation(&mut few, sheet, self.tape);
        if self.callable == DEFINITIONS.len() {
            // The truth hears places in runs, so the loop that has the side may be before the one that has the truth.
            let heard = few.pick::<S::Value>(sheet, self.tape);
            let heard = heard.along(&self.tape.runs());
            many.aside(heard, sheet, self.tape);
        }
        S::across(&mut pool.one, &mut few, &Spans::whole(), sheet, self.tape);
        S::across(&mut pool.one, &mut many, &Spans::whole(), sheet, self.tape);
        self.in_runs(sheet, &mut pool.many, &mut few);
    }

    /// Sums in runs that a delay keeps, heard back in the places of runs and summed there, so that one loop may write
    /// what is kept and read it.
    fn kept_sums<'p, S: Grows, C: Side, const MANY: usize, const FEW: usize>(
        &mut self,
        sheet: Sheet<'p, S>,
        pool: &mut Pool<'p, S, C>,
    ) {
        let mut many = pool.one.in_each::<MANY>(sheet, self.tape);
        // Summed by even runs, and read by one that has all places, which ends no sooner than they do.
        let by = Spans::new("a", [MANY / FEW; FEW]).expect("the places are cut evenly");
        let mut all = [0; FEW];
        all[self.tape.below(FEW)] = MANY;
        let read = Spans::new("key", all).expect("one run has all places");
        let mut sums = Shelves::new();
        S::across(&mut sums, &mut many, &by, sheet, self.tape);
        // It is one of these kinds, as the set chose.
        for sum in sums.value {
            many.put(latest(self.tape.value()).of(sum).along(&read));
        }
        for sum in sums.other {
            many.put(latest(self.tape.value()).of(sum).along(&read));
        }
        for _ in 0..2 {
            S::across(&mut pool.one, &mut many, &Spans::whole(), sheet, self.tape);
        }
    }

    /// Signals that are constant in each run whose owner has some truth, and need what they were before in the others.
    fn at_rest<'p, S: Grows, C: Side, const MANY: usize, const FEW: usize>(
        &mut self,
        sheet: Sheet<'p, S>,
        pool: &mut Pool<'p, S, C>,
    ) {
        let (runs, some) = (self.tape.runs_of(8), self.tape.runs::<FEW, PLACES>());
        let mut few: Shelves<'p, S, C, FEW> = pool.one.in_each(sheet, self.tape);
        // Each owner has a truth of its own, so one is at rest while another is awake.
        let given = pool.many.pick::<bool>(sheet, self.tape).along(&some);
        let moves = pool.many.pick::<S::Value>(sheet, self.tape).along(&some);
        let mut inside = pool.one.in_each(sheet, self.tape);
        inside.put(moves.along(&runs));
        // This hears constants alone, and has other runs.
        let level = [(); 2].map(|()| sheet.always(self.tape.value()));
        let level: Signal<'p, S, C, S::Value, FEW> =
            choose(S::Value::test(level[0], level[1]), level[0], level[1]);
        // Mostly a loop stops at these too, and else they have a row.
        let level = level.along(&[self.tape.runs(), self.tape.runs_of(8)][self.tape.below(2)]);
        let cuts = (
            latest::<C, C, bool, FEW>(self.tape.value::<S, _>()),
            latest::<C, C, S::Value, MANY>(self.tape.value()),
        );
        let mut left = sheet.feedback(cuts, |(was, before)| {
            // The truth may be of the tick before, and be worked out anew before a loop asks for it.
            let truth = [given, was][self.tape.below(2)];
            let truth = truth.along(&runs);
            if self.tape.below(2) == 0 {
                inside.put(latest::<C, C, bool, MANY>(self.tape.value::<S, _>()).of(truth));
            }
            inside.put(before);
            let mut sums = Shelves::new();
            sums.put(few.pick::<S::Value>(sheet, self.tape));
            for _ in 0..2 {
                S::across(&mut sums, &mut inside, &runs, sheet, self.tape);
            }
            let sum = sums.pick::<S::Value>(sheet, self.tape);
            let wakes = S::Value::test(sum, few.pick(sheet, self.tape));
            for _ in 0..3 {
                // An operation hears the last ones the most.
                inside.put([sum.along(&runs), before, level][self.tape.below(3)]);
                S::operation(&mut inside, sheet, self.tape);
            }
            let mut left = Shelves::new();
            let next = inside.or_constant::<S::Value>(truth, sheet, self.tape);
            left.put(next);
            left.put(inside.or_constant::<S::Other>(truth, sheet, self.tape));
            left.put(inside.or_constant::<bool>(truth, sheet, self.tape));
            S::operation(&mut left, sheet, self.tape);
            ((wakes, next), left)
        });
        let other = self.tape.runs();
        for runs in [&runs, &other] {
            S::across(&mut few, &mut left, runs, sheet, self.tape);
            S::across(&mut pool.one, &mut few, &Spans::whole(), sheet, self.tape);
        }
        S::across(&mut pool.one, &mut left, &Spans::whole(), sheet, self.tape);
        // One that is heard at rest too, so that no loop may go past.
        if self.tape.below(4) == 0 {
            // Along the other runs it is heard outside the loop.
            let runs = [&runs, &other][self.tape.below(2)];
            S::across(&mut few, &mut inside, runs, sheet, self.tape);
        }
        self.in_runs(sheet, &mut pool.many, &mut few);
    }

    /// One more signal of each size that hears the other in runs.
    fn in_runs<'p, S: Grows, C: Side, const MANY: usize, const FEW: usize>(
        &mut self,
        sheet: Sheet<'p, S>,
        many: &mut Shelves<'p, S, C, MANY>,
        few: &mut Shelves<'p, S, C, FEW>,
    ) {
        let runs = self.tape.runs();
        S::across(few, many, &runs, sheet, self.tape);
        match self.tape.below(4) {
            0 => many.put(few.pick::<S::Other>(sheet, self.tape).along(&runs)),
            1 => many.put(few.pick::<bool>(sheet, self.tape).along(&runs)),
            _ => many.put(few.pick::<S::Value>(sheet, self.tape).along(&runs)),
        }
    }

    /// A definition in each of `N` places, which nothing else in the circuit has.
    fn of_size<'p, S: Grows, C: Side, const N: usize>(
        &mut self,
        sheet: Sheet<'p, S>,
        one: &mut Shelves<'p, S, C, 1>,
    ) {
        let mut many = one.in_each::<N>(sheet, self.tape);
        many.choice::<S::Value>(sheet, self.tape);
        self.call_each(sheet, &mut many);
        many.choice::<S::Value>(sheet, self.tape);
        S::across(one, &mut many, &Spans::whole(), sheet, self.tape);
    }

    /// A definition in each of the places, with places of its own inside: what a random definition gives of one place of
    /// each kind.
    fn call_each<'p, S: Grows, C: Side, const N: usize>(
        &mut self,
        sheet: Sheet<'p, S>,
        many: &mut Shelves<'p, S, C, N>,
    ) {
        // Now and then one that has a call at many places itself, and seldom, because its places are 11 times as many.
        let which = usize::from(self.callable > 1 && self.tape.below(8) == 0);
        let (choices, how) = (self.tape.choices, (self.clocks, self.calls));
        let names = (("a", "b", "c", "a2"), ("u", "v", "w", "u2"));
        let single = Circuit::<S, On<C, Single<S>, Single<S>>>::new(
            SINGLES[which],
            names,
            |sheet, inputs| {
                let (a, b, c, second) = inputs;
                let inputs = (a, b, c, a.each(), b.each(), c.each(), second);
                let (value, other, truth, .., second) = match self.calls {
                    Calls::Copied => body(choices, how, which, sheet, inputs),
                    Calls::Kept | Calls::Changed(_) => {
                        sheet.call(&definition::<S, C>(choices, how, which), inputs)
                    }
                };
                (value, other, truth, second)
            },
        );
        let inputs = (
            many.pick(sheet, self.tape),
            many.pick(sheet, self.tape),
            many.pick(sheet, self.tape),
            many.pick(sheet, self.tape),
        );
        let (values, others, truths, second) = sheet.call_each(&single, inputs);
        many.put(second);
        many.put(values);
        many.put(others);
        many.put(truths);
    }

    fn earlier<'p, S: Grows, C: Side, F: Side, K: Drawn<S>, const N: usize>(
        &mut self,
        sheet: Sheet<'p, S>,
        pools: &mut Pools<'p, S>,
        to: for<'a> fn(&'a mut Pool<'p, S, C>) -> &'a mut Shelves<'p, S, C, N>,
        from: for<'a> fn(&'a mut Pool<'p, S, F>) -> &'a mut Shelves<'p, S, F, N>,
    ) {
        let now = from(F::pool(pools)).pick::<K>(sheet, self.tape);
        to(C::pool(pools)).put(latest(self.tape.value()).of(now));
    }

    /// Two signals that need each other, with more of the circuit inside the loop.
    fn feedback<'p, S: Grows, C: Side, F: Side, K: Drawn<S>, L: Drawn<S>, const N: usize>(
        &mut self,
        sheet: Sheet<'p, S>,
        pools: &mut Pools<'p, S>,
        to: for<'a> fn(&'a mut Pool<'p, S, C>) -> &'a mut Shelves<'p, S, C, N>,
        from: for<'a> fn(&'a mut Pool<'p, S, F>) -> &'a mut Shelves<'p, S, F, N>,
    ) {
        let cuts = (
            latest::<C, F, K, N>(self.tape.value()),
            latest::<F, C, L, N>(self.tape.value()),
        );
        sheet.feedback(cuts, |(x, y)| {
            to(C::pool(pools)).put(x);
            from(F::pool(pools)).put(y);
            let inside = self.tape.below(5);
            self.steps(inside, sheet, pools);
            let next = (
                from(F::pool(pools)).needs(y, sheet, self.tape),
                to(C::pool(pools)).needs(x, sheet, self.tape),
            );
            (next, ())
        });
    }
}

const SOUND: Names = ("a", "b", "c", "as", "bs", "cs", "a2");
const FRAME: Names = ("d", "e", "f", "ds", "es", "fs", "d2");
const HEARD: Names = ("u", "v", "w", "us", "vs", "ws", "u2");
const DRAWN: Names = ("x", "y", "z", "xs", "ys", "zs", "x2");

pub fn one<S: Grows>(tape: &mut Tape<'_>, calls: Calls) -> Circuit<S, One<S>> {
    Circuit::new("one", (SOUND, HEARD), |sheet, inputs| {
        let mut pools = Pools::new();
        pools.sound.put(inputs);
        let mut growth = Growth::new(tape, 1, calls);
        growth.steps(growth.left, sheet, &mut pools);
        pools.sound.picked(sheet, tape)
    })
}

pub fn two<S: Grows>(tape: &mut Tape<'_>, calls: Calls) -> Circuit<S, Two<S>> {
    Circuit::new(
        "two",
        ((SOUND, HEARD), (FRAME, DRAWN)),
        |sheet, (sound, frame)| {
            let mut pools = Pools::new();
            pools.sound.put(sound);
            pools.frame.put(frame);
            let mut growth = Growth::new(tape, 2, calls);
            growth.steps(growth.left, sheet, &mut pools);
            (
                pools.sound.picked(sheet, tape),
                pools.frame.picked(sheet, tape),
            )
        },
    )
}
