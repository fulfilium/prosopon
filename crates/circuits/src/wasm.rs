//! A circuit as a WebAssembly module, which plays blocks of ticks.
//!
//! It computes what the [run](crate::Circuit::start) computes. A layer is a local variable that holds what the run holds in
//! its row, unless that is a constant or a copy. A tick is one round of a loop: each layer after its parts, and then each
//! delay and each crossing takes the value of its part, all at once.
//!
//! A row of more than eight places is worked out in a loop over its places, eight in a round, and so is a row that another
//! one hears in runs of its places. Such layers with one number of places share a loop where they can, so the locals hold
//! eight places of each. What another loop hears goes through memory.
//!
//! A layer that is heard only through one side of a choice is worked out only when the choice hears that side.

mod block;
pub(crate) mod bytes;
mod order;

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

pub use bytes::{Both, Instruction, Lane, Local, Width};
use bytes::{EIGHT, Function, VECTOR};

use crate::circuit::{Circuit, ClockName, Faces, Table};
use crate::layer::{All, At, Id, Layer};
use crate::set::{Answers, Ask, Kind, Question, Set};

/// What the compiler asks of a kind: which value of WebAssembly it is. It is a truth, an `f32` or an `f64`, because these
/// are the lanes that there are.
pub trait Held {
    const LANE: Lane;

    /// A value as it stands in memory, in as many bytes as its [`Lane`] has, the lowest first. A truth is 0 or 1.
    fn bytes(&self) -> Vec<u8>;
}

impl Held for bool {
    const LANE: Lane = Lane::Truth;

    fn bytes(&self) -> Vec<u8> {
        i32::from(*self).to_le_bytes().to_vec()
    }
}

/// What the compiler asks of an operation: the instructions that leave its value on the stack. It is the value that the
/// operation gives in Rust.
pub trait Coded {
    fn code(&self, code: &mut Code<'_>);
}

/// A set whose circuits compile: each kind is [`Held`], and each operation is [`Coded`].
pub trait Compiles: Answers<Begins> + for<'a, 'b> Answers<&'b mut Code<'a>> {}

impl<S: Answers<Begins> + for<'a, 'b> Answers<&'b mut Code<'a>>> Compiles for S {}

/// A circuit compiled.
///
/// The module exports its memory as `memory`, and a function for each clock of the circuit, by its number in `clocks`. All
/// of them share the state, so a caller gives the order of the ticks of several clocks as the order of its calls. Each
/// function takes the address of a block of inputs, that of a block of outputs, and a number of ticks of its clock. A block
/// has a record for each tick, and a [`Record`] says what stands in one.
///
/// The memory begins with the state, and then come the rows that a tick keeps for itself. A caller puts its blocks after
/// them, from `free` on, at multiples of 16, and makes the memory larger for them.
pub struct Compiled {
    pub bytes: Vec<u8>,
    /// The state before the first tick, with which the memory begins.
    pub state: Vec<u8>,
    /// Where the blocks of a caller may begin.
    pub free: usize,
    /// Where the row of each delay and each crossing stands in the state, in the order of the circuit
    /// [written out](Circuit::written_out). What one call keeps stands together.
    pub kept: Vec<(Id, Range<usize>)>,
    /// In the order of the circuit's [`Faces`].
    pub clocks: Vec<Blocks>,
}

/// What goes in and out at each tick of a clock.
pub struct Blocks {
    pub clock: ClockName,
    pub inputs: Record,
    pub outputs: Record,
}

/// The rows of a tick, one after another. A truth is 0 or 1 in four bytes and another value is as Rust has it, the lowest
/// byte first. A row of several places begins at a multiple of 16 and has whole vectors, and a row of more than eight has
/// whole groups of eight places, so it may end with places that say nothing.
#[derive(Default)]
pub struct Record {
    /// Each layer of the circuit [written out](Circuit::written_out) with the byte at which its row begins, in the order of
    /// the inputs or the outputs.
    pub rows: Vec<(Id, usize)>,
    /// From one record to the next.
    pub size: usize,
}

impl Record {
    fn new(rows: impl Iterator<Item = (Id, Lane, usize)>) -> Self {
        let mut record = Record::default();
        let mut largest = 1;
        for (id, lane, places) in rows {
            let Range { start, end } = row(lane, places, record.size);
            record.rows.push((id, start));
            record.size = end;
            largest = largest.max(alignment(lane, places));
        }
        record.size = record.size.next_multiple_of(largest);
        record
    }
}

fn alignment(lane: Lane, places: usize) -> usize {
    match width(places) {
        Width::One => lane.size(),
        Width::Lanes => VECTOR,
    }
}

/// Where a row stands in memory when the one before it ends at `after`.
fn row(lane: Lane, places: usize, after: usize) -> Range<usize> {
    let start = after.next_multiple_of(alignment(lane, places));
    let filled = match places {
        0..=EIGHT => places,
        _ => places.next_multiple_of(EIGHT),
    };
    start..start + vectors(lane, filled) * alignment(lane, places)
}

fn width(places: usize) -> Width {
    match places {
        1 => Width::One,
        _ => Width::Lanes,
    }
}

/// How many values of WebAssembly a row is.
fn vectors(lane: Lane, places: usize) -> usize {
    match width(places) {
        Width::One => 1,
        Width::Lanes => places.div_ceil(lane.count()),
    }
}

/// What a kind is, and which value of a layer the compiler has.
#[doc(hidden)]
pub struct Begins;

#[doc(hidden)]
pub enum Before {
    /// The value at each tick.
    Constant(Vec<u8>),
    /// The first value of a delay or a crossing.
    First(Vec<u8>),
    Nothing,
}

impl<S: Set> Question<S> for Begins {
    type Answer = (Lane, Before);
}

impl<S: Set, K: Kind<S> + Held> Ask<S, K> for Begins {
    fn ask(self, layer: &Layer<S, K>) -> (Lane, Before) {
        let before = match layer {
            Layer::Is(value) => Before::Constant(value.bytes()),
            Layer::Earlier { first, .. } => Before::First(first.bytes()),
            Layer::Input
            | Layer::Choose { .. }
            | Layer::Each(_)
            | Layer::Operation(_)
            | Layer::Output { .. } => Before::Nothing,
        };
        (K::LANE, before)
    }
}

/// The values of a layer in a function.
#[derive(Clone)]
struct Row {
    lane: Lane,
    places: usize,
    held: Holds,
}

/// The locals of a row have all its places, or eight of them while a loop goes over the row.
#[derive(Clone)]
enum Holds {
    /// The same bytes in each place.
    Constant(Vec<u8>),
    /// The same vector for each of its vectors.
    Each(Local),
    Locals(Vec<Local>),
    /// All its places stand in memory too.
    Memory(Address, Vec<Local>),
}

#[derive(Clone, Copy)]
struct Address {
    base: Local,
    offset: usize,
}

/// One value for each vector of a row, but for those of eight places alone.
fn locals(function: &mut Function, lane: Lane, places: usize) -> Vec<Local> {
    let locals = 0..vectors(lane, places.min(EIGHT));
    locals
        .map(|_| function.local(lane, width(places)))
        .collect()
}

impl Row {
    fn vectors(&self) -> usize {
        vectors(self.lane, self.places.min(EIGHT))
    }

    /// Whether another row with `places` that is this one in each place holds it without an instruction.
    fn is_each(&self, places: usize) -> bool {
        matches!(self.held, Holds::Constant(_) | Holds::Each(_)) || width(places) == Width::One
    }

    fn get(&self, function: &mut Function, vector: usize) {
        match &self.held {
            Holds::Constant(bytes) => function.constant(self.lane, width(self.places), bytes),
            Holds::Each(local) => function.get(*local),
            Holds::Locals(locals) | Holds::Memory(_, locals) => function.get(locals[vector]),
        }
    }

    fn load(&self, function: &mut Function, locals: &[Local], from: Address) {
        let width = width(self.places);
        for (vector, local) in locals.iter().enumerate() {
            function.load(self.lane, width, from.base, from.offset + vector * VECTOR);
            function.set(*local);
        }
    }

    /// Takes the eight places from `place` on out of memory, if they are there.
    fn load_at(&self, function: &mut Function, place: Local) {
        if let Holds::Memory(from, locals) = &self.held {
            let from = from.at(function, place, self.lane);
            self.load(function, locals, from);
        }
    }

    fn store(&self, function: &mut Function, to: Address) {
        let width = width(self.places);
        for vector in 0..self.vectors() {
            let offset = to.offset + vector * VECTOR;
            function.store(self.lane, width, to.base, offset, |function| {
                self.get(function, vector);
            });
        }
    }
}

impl Address {
    /// Where a place of a row stands that begins here.
    fn at(self, function: &mut Function, place: Local, lane: Lane) -> Self {
        Address {
            base: function.address(self.base, place, lane),
            ..self
        }
    }
}

/// The places of a part that one place of an operation hears.
struct Run {
    /// The first place.
    from: Value,
    /// How many times eight places a loop goes over.
    eights: usize,
    /// The places after those.
    rest: Vec<Value>,
}

enum Value {
    Constant(Vec<u8>),
    /// A lane of a vector.
    Lane(Local, usize),
    Memory(Address),
}

impl Value {
    fn get(&self, function: &mut Function, lane: Lane) {
        match self {
            Value::Constant(bytes) => function.constant(lane, Width::One, bytes),
            Value::Lane(local, at) => {
                function.get(*local);
                function.extract(lane, *at);
            }
            Value::Memory(Address { base, offset }) => {
                function.load(lane, Width::One, *base, *offset);
            }
        }
    }

    /// The value that many places further, when a loop goes over the places from this one on.
    fn at(&self, function: &mut Function, place: Local, lane: Lane) -> Self {
        match self {
            Value::Constant(bytes) => Value::Constant(bytes.clone()),
            Value::Lane(local, at) => Value::Lane(*local, *at),
            Value::Memory(address) => Value::Memory(address.at(function, place, lane)),
        }
    }

    /// A vector of the eight places from this one on.
    fn eight(&self, function: &mut Function, lane: Lane, vector: usize) {
        match self {
            Value::Constant(bytes) => function.constant(lane, Width::Lanes, bytes),
            Value::Lane(local, _) => function.get(*local),
            Value::Memory(Address { base, offset }) => {
                function.load(lane, Width::Lanes, *base, offset + vector * VECTOR);
            }
        }
    }
}

/// Where the instructions of an operation go. They are for one place, or for the places of one vector, and what is said
/// once here is right for both.
pub struct Code<'a> {
    function: &'a mut Function,
    rows: &'a BTreeMap<Id, Row>,
    width: Width,
    /// How many places the layer has.
    places: usize,
    /// The first place of the eight that a loop is at.
    first: Local,
    /// Which vector of the eight, or which place when the instructions are for one.
    vector: usize,
}

/// The high halves of two vectors.
const HIGH: [u8; VECTOR] = [8, 9, 10, 11, 12, 13, 14, 15, 24, 25, 26, 27, 28, 29, 30, 31];

impl Code<'_> {
    #[must_use]
    pub fn width(&self) -> Width {
        self.width
    }

    /// The values of a part in these places, when its lanes are as wide as those of the operation.
    pub fn at<K>(&mut self, part: At<K>) {
        self.row(part, self.vector);
    }

    /// The values in these places of a part whose lanes are half as wide. They come in the low half of a vector.
    pub fn low<K>(&mut self, part: At<K>) {
        match self.width {
            Width::One => self.at(part),
            Width::Lanes => {
                self.row(part, self.vector / 2);
                if self.vector % 2 == 1 {
                    self.row(part, self.vector / 2);
                    self.function.shuffle(HIGH);
                }
            }
        }
    }

    /// The operation on parts whose lanes are twice as wide: `code` for each of the two vectors with these places, and
    /// then the bytes `both` of the two answers.
    pub fn halves(&mut self, both: [u8; VECTOR], code: impl Fn(&mut Code<'_>)) {
        match self.width {
            Width::One => code(self),
            Width::Lanes => {
                for vector in [self.vector * 2, self.vector * 2 + 1] {
                    code(&mut Code {
                        function: self.function,
                        vector,
                        ..*self
                    });
                }
                self.function.shuffle(both);
            }
        }
    }

    /// One vector of a part, or its value when it has one place. After the last vector comes the last again.
    fn row<K, Heard>(&mut self, part: At<K, Heard>, vector: usize) {
        let row = &self.rows[&part.id()];
        row.get(self.function, vector.min(row.vectors() - 1));
    }

    /// All the places of a part that a place of the operation hears, joined to one value. The place `n` goes to the lane
    /// `n % 8`, and then the lanes are joined from the first on. `nothing` is the value that joined to another leaves it.
    pub fn all<K: Held>(&mut self, part: All<K>, nothing: &K, join: Both) {
        match self.rows[&part.id()].places.checked_div(self.places) {
            None | Some(0) => self.constant(nothing),
            Some(1) => self.row(part, self.vector),
            Some(count) => self.lanes(K::LANE, |code| code.joined(part, count, nothing, join)),
        }
    }

    fn joined<K: Held>(&mut self, part: All<K>, count: usize, nothing: &K, join: Both) {
        let run = self.run(part, count);
        let per_vector = K::LANE.count();
        let mut lanes = vec![];
        if run.eights > 0 {
            for _ in 0..EIGHT / per_vector {
                self.function
                    .constant(K::LANE, Width::Lanes, &nothing.bytes());
                lanes.push(self.keep(K::LANE, Width::Lanes));
            }
            self.function.over(run.eights * EIGHT, |function, place| {
                let from = run.from.at(function, place, K::LANE);
                for (vector, lane) in lanes.iter().enumerate() {
                    function.get(*lane);
                    from.eight(function, K::LANE, vector);
                    function.write(join.lanes);
                    function.set(*lane);
                }
            });
        }
        for at in 0..count.min(EIGHT) {
            let whole = lanes
                .get(at / per_vector)
                .map(|lane| Value::Lane(*lane, at % per_vector));
            let rest = run.rest.iter().skip(at).step_by(EIGHT);
            for (n, value) in whole.iter().chain(rest).enumerate() {
                value.get(self.function, K::LANE);
                if n > 0 {
                    self.write(join.one);
                }
            }
            if at > 0 {
                self.write(join.one);
            }
        }
    }

    /// `code` for one place after another, when each hears places of its own.
    fn lanes(&mut self, lane: Lane, code: impl Fn(&mut Code<'_>)) {
        match self.width {
            Width::One => code(self),
            Width::Lanes => {
                let vector = self.vector * lane.count();
                let Code {
                    rows,
                    places,
                    first,
                    ..
                } = *self;
                self.function.gather(lane, |function, at| {
                    code(&mut Code {
                        function,
                        rows,
                        width: Width::One,
                        places,
                        first,
                        vector: vector + at,
                    });
                });
            }
        }
    }

    /// The `count` places of a part that this one place hears.
    fn run<K, Heard>(&mut self, part: At<K, Heard>, count: usize) -> Run {
        let Row { lane, places, held } = &self.rows[&part.id()];
        let eights = if count > EIGHT { count / EIGHT } else { 0 };
        let (eights, value): (_, Box<dyn Fn(usize) -> Value>) = match held {
            Holds::Constant(bytes) => (eights, Box::new(|_| Value::Constant(bytes.clone()))),
            Holds::Each(local) => (eights, Box::new(|_| Value::Lane(*local, 0))),
            Holds::Locals(locals) => {
                let lane = |at| Value::Lane(locals[at / lane.count()], at % lane.count());
                (0, Box::new(lane))
            }
            Holds::Memory(row, _) => {
                let from = self.first_heard(*row, *lane, *places);
                let place = move |at| {
                    let offset = from.offset + at * lane.size();
                    Value::Memory(Address { offset, ..from })
                };
                (eights, Box::new(place))
            }
        };
        Run {
            from: value(0),
            eights,
            rest: (eights * EIGHT..count).map(value).collect(),
        }
    }

    /// Where the run begins that this one place hears of a row in memory with `of` places. It is what
    /// [`first_heard`](crate::layer::first_heard) says. The places after the last one hear what the last hears.
    fn first_heard(&mut self, row: Address, lane: Lane, of: usize) -> Address {
        if self.places == 1 {
            return row;
        }
        let place = self.function.local(Lane::Truth, Width::One);
        self.get(self.first);
        self.function.size(self.vector);
        self.write(bytes::I32_ADD);
        self.function.tee(place);
        self.function.size(self.places - 1);
        self.get(place);
        self.function.size(self.places);
        self.write(bytes::I32_BELOW);
        self.write(bytes::SELECT.one);
        self.set(place);

        self.get(place);
        if of < self.places {
            self.function.size(self.places / of);
            self.write(bytes::I32_DIVIDE);
        } else {
            self.function.size(of / self.places);
            self.write(bytes::I32_MULTIPLY);
        }
        self.set(place);
        row.at(self.function, place, lane)
    }

    pub fn write(&mut self, instruction: Instruction) {
        self.function.write(instruction);
    }

    pub fn both(&mut self, both: Both) {
        self.write(match self.width {
            Width::One => both.one,
            Width::Lanes => both.lanes,
        });
    }

    /// A constant, in each lane when there are lanes.
    pub fn constant<K: Held>(&mut self, value: &K) {
        self.function.constant(K::LANE, self.width, &value.bytes());
    }

    pub fn vector(&mut self, bytes: [u8; VECTOR]) {
        self.function.vector(bytes);
    }

    pub fn shuffle(&mut self, bytes: [u8; VECTOR]) {
        self.function.shuffle(bytes);
    }

    pub fn extract(&mut self, lane: Lane, at: usize) {
        self.function.extract(lane, at);
    }

    pub fn i32(&mut self, value: i32) {
        self.function.i32(value);
    }

    pub fn i64(&mut self, value: i64) {
        self.function.i64(value);
    }

    /// Takes a value off the stack, for more than one use.
    pub fn keep(&mut self, lane: Lane, width: Width) -> Local {
        let local = self.function.local(lane, width);
        self.function.set(local);
        local
    }

    pub fn get(&mut self, local: Local) {
        self.function.get(local);
    }

    pub fn set(&mut self, local: Local) {
        self.function.set(local);
    }

    /// `code`, when the truth before it, which is one value, holds.
    pub fn when(&mut self, code: impl FnOnce(&mut Code<'_>)) {
        self.function.open();
        code(self);
        self.function.close();
    }
}

impl<S: Set> Question<S> for &mut Code<'_> {
    type Answer = ();
}

impl<S: Set, K: Kind<S> + Held> Ask<S, K> for &mut Code<'_>
where
    K::Operation: Coded,
{
    fn ask(self, layer: &Layer<S, K>) {
        match layer {
            Layer::Choose {
                when,
                then,
                otherwise,
            } => {
                self.at(*then);
                self.at(*otherwise);
                if K::LANE.size() == Lane::Truth.size() {
                    self.at(*when);
                } else {
                    self.low(*when);
                    if self.width == Width::Lanes {
                        self.write(bytes::I64X2_OF_I32X4);
                    }
                }
                self.both(bytes::SELECT);
            }
            Layer::Each(one) => {
                let places = self.rows[&one.id()].places;
                if places == self.places {
                    self.at(*one);
                } else if places == 1 {
                    self.at(*one);
                    self.function.fill(K::LANE);
                } else {
                    self.lanes(K::LANE, |code| {
                        let run = code.run(*one, 1);
                        run.from.get(code.function, K::LANE);
                    });
                }
            }
            Layer::Operation(operation) => operation.code(self),
            // These have their values without an instruction, from the module or from memory.
            Layer::Is(_) | Layer::Input | Layer::Earlier { .. } | Layer::Output { .. } => {}
        }
    }
}

impl<S: Compiles, F: Faces<S>> Circuit<S, F> {
    /// The WebAssembly module that computes what the [run](Circuit::start) does, a block of ticks at a time.
    ///
    /// Each layer that somebody hears has locals of its own, for eight places at most, and more where it hears another in runs
    /// of its places. An engine may refuse a function with too many of them: V8 does with more than 50,000. The calls of
    /// [`call_each`](crate::Sheet::call_each) are one loop, so their number does not count.
    #[must_use]
    pub fn compile(&self) -> Compiled {
        let circuit = self.written_out();
        let table = &circuit.definition.table;
        let sizes = sizes(table);
        let kind = |id: Id| {
            let (lane, _) = S::answer(&table.node(id).layer, Begins);
            (id, lane, table.node(id).places)
        };
        let (mut state, mut kept) = (vec![], vec![]);
        let (mut begin, []) = Function::new();
        let zero = begin.local(Lane::Truth, Width::One);
        for (id, node) in circuit.layers() {
            let (lane, Before::First(first)) = S::answer(&node.layer, Begins) else {
                continue;
            };
            let at = row(lane, node.places, state.len());
            state.resize(at.start, 0);
            state.extend(first.iter().cycle().take(at.len()));
            // A memory is all zeros before it is filled.
            if first.iter().any(|byte| *byte != 0) {
                let begins = Row {
                    lane,
                    places: node.places,
                    held: Holds::Constant(first),
                };
                let to = Address {
                    base: zero,
                    offset: at.start,
                };
                match node.places {
                    0..=EIGHT => begins.store(&mut begin, to),
                    places => begin.over(places, |begin, place| {
                        let to = to.at(begin, place, lane);
                        begins.store(begin, to);
                    }),
                }
            }
            kept.push((id, at));
        }
        state.resize(state.len().next_multiple_of(VECTOR), 0);

        let clocks: Vec<_> = F::clocks()
            .into_iter()
            .map(|clock| {
                let on = |id: &Id| table.node(*id).clock == clock;
                let (inputs, outputs) = (circuit.inputs(), circuit.outputs());
                Blocks {
                    clock,
                    inputs: Record::new(inputs.map(|(id, _)| id).filter(on).map(kind)),
                    outputs: Record::new(outputs.map(|(id, _)| id).filter(on).map(kind)),
                }
            })
            .collect();
        // Each function begins its rows after the state, because no function needs them after a tick.
        let mut free = state.len();
        let mut functions = vec![];
        for (at, blocks) in clocks.iter().enumerate() {
            let (function, end) = block::block(table, &sizes, &kept, state.len(), blocks);
            functions.push((at.to_string(), function));
            free = free.max(end);
        }
        Compiled {
            bytes: bytes::module(free, begin, functions),
            state,
            free: free.next_multiple_of(VECTOR),
            kept,
            clocks,
        }
    }
}

/// The numbers of places whose rows a loop works out and memory keeps: those above eight, and those of a row that hears
/// another in runs, and of that other.
fn sizes<S: Set>(table: &Table<S>) -> BTreeSet<usize> {
    let mut sizes = BTreeSet::new();
    for (at, node) in table.nodes.iter().enumerate() {
        if node.places > EIGHT {
            sizes.insert(node.places);
        }
        for part in table.parts(Id(at)) {
            let of = table.node(part).places;
            if of != node.places && of != 1 && node.places != 1 {
                sizes.extend([of, node.places]);
            }
        }
    }
    sizes
}
