//! A circuit as a WebAssembly module, which plays blocks of ticks.
//!
//! It computes what the [run](crate::Circuit::start) computes. A layer is a local variable that holds what the run holds in
//! its row, unless that is a constant or a copy. A tick is one round of a loop: each layer after its parts, and then each
//! delay and each crossing takes the value of its part, all at once.
//!
//! A layer that is heard only through one side of a choice is worked out only when the choice hears that side.

pub(crate) mod bytes;
mod order;

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

pub use bytes::{Both, Instruction, Lane, Local, Width};
use bytes::{Function, VECTOR};

use crate::circuit::{Circuit, ClockName, Faces, Table};
use crate::layer::{At, Id, Layer, Shape};
use crate::set::{Answers, Ask, Kind, Question, Set};
use order::Step;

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
/// The memory begins with the state. A caller puts its blocks after that, at multiples of 16, and makes the memory larger
/// for them.
pub struct Compiled {
    pub bytes: Vec<u8>,
    /// The state before the first tick, with which the memory begins.
    pub state: Vec<u8>,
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
/// byte first. A row of several places begins at a multiple of 16 and has whole vectors, so it may end with places that
/// say nothing.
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
    start..start + vectors(lane, places) * alignment(lane, places)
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

#[derive(Clone)]
enum Holds {
    /// The same bytes in each place.
    Constant(Vec<u8>),
    /// The same vector for each of its vectors.
    Each(Local),
    Locals(Vec<Local>),
}

fn locals(function: &mut Function, lane: Lane, places: usize) -> Vec<Local> {
    let locals = 0..vectors(lane, places);
    locals
        .map(|_| function.local(lane, width(places)))
        .collect()
}

impl Row {
    fn vectors(&self) -> usize {
        vectors(self.lane, self.places)
    }

    fn get(&self, function: &mut Function, vector: usize) {
        match &self.held {
            Holds::Constant(bytes) => function.constant(self.lane, width(self.places), bytes),
            Holds::Each(local) => function.get(*local),
            Holds::Locals(locals) => function.get(locals[vector]),
        }
    }

    fn load(&self, function: &mut Function, locals: &[Local], address: Local, offset: usize) {
        let width = width(self.places);
        for (vector, local) in locals.iter().enumerate() {
            function.load(self.lane, width, address, offset + vector * VECTOR);
            function.set(*local);
        }
    }

    fn store(&self, function: &mut Function, address: Local, offset: usize) {
        let width = width(self.places);
        for vector in 0..self.vectors() {
            let offset = offset + vector * VECTOR;
            function.store(self.lane, width, address, offset, |function| {
                self.get(function, vector);
            });
        }
    }
}

/// Where the instructions of an operation go. They are for one place, or for the places of one vector, and what is said
/// once here is right for both.
pub struct Code<'a> {
    function: &'a mut Function,
    rows: &'a BTreeMap<Id, Row>,
    width: Width,
    /// Which vector of the row.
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
        self.nth(part, self.vector);
    }

    /// The values in these places of a part whose lanes are half as wide. They come in the low half of a vector.
    pub fn low<K>(&mut self, part: At<K>) {
        match self.width {
            Width::One => self.at(part),
            Width::Lanes => {
                self.nth(part, self.vector / 2);
                if self.vector % 2 == 1 {
                    self.nth(part, self.vector / 2);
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
                        rows: self.rows,
                        width: self.width,
                        vector,
                    });
                }
                self.function.shuffle(both);
            }
        }
    }

    /// How many places a part has.
    #[must_use]
    pub fn places<K, Heard>(&self, part: At<K, Heard>) -> usize {
        self.rows[&part.id()].places
    }

    /// One vector of a part that has a place, or its value when it has one. After the last vector comes the last again.
    pub fn nth<K, Heard>(&mut self, part: At<K, Heard>, vector: usize) {
        let row = &self.rows[&part.id()];
        row.get(self.function, vector.min(row.vectors() - 1));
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
        let (rows, width, vector) = (self.rows, self.width, self.vector);
        self.function.when(|function| {
            code(&mut Code {
                function,
                rows,
                width,
                vector,
            });
        });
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
                self.nth(*one, 0);
                self.function.fill(K::LANE);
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
    /// Each layer that somebody hears has locals of its own, and an engine may refuse a function with too many of them: V8
    /// does with more than 50,000.
    #[must_use]
    pub fn compile(&self) -> Compiled {
        let circuit = self.written_out();
        let table = &circuit.definition.table;
        let kind = |id: Id| {
            let (lane, _) = S::answer(&table.node(id).layer, Begins);
            (id, lane, table.node(id).places)
        };
        let (mut state, mut kept) = (vec![], vec![]);
        for (id, node) in circuit.layers() {
            let (lane, Before::First(first)) = S::answer(&node.layer, Begins) else {
                continue;
            };
            let at = row(lane, node.places, state.len());
            state.resize(at.start, 0);
            state.extend(first.iter().cycle().take(first.len() * node.places));
            state.resize(at.end, 0);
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
        let functions = clocks.iter().enumerate();
        let functions = functions.map(|(at, blocks)| (at.to_string(), block(table, &kept, blocks)));
        Compiled {
            bytes: bytes::module(&state, functions.collect()),
            state,
            kept,
            clocks,
        }
    }
}

/// The function that takes a block of ticks of one clock.
fn block<S: Compiles>(table: &Table<S>, kept: &[(Id, Range<usize>)], blocks: &Blocks) -> Function {
    let (mut function, [input, output, ticks]) = Function::new();
    // It is never set, and a local begins with 0, which is where the state is.
    let state = function.local(Lane::Truth, Width::One);
    let on = |id: Id| table.node(id).clock == blocks.clock;

    // Each delay and each crossing that this clock hears or gives a value, with that value when it does.
    let mut cuts = vec![];
    let mut rows = BTreeMap::new();
    for (id, at) in kept {
        let part = table.parts(*id).into_iter().find(|part| on(*part));
        if on(*id) || part.is_some() {
            let node = table.node(*id);
            let (lane, _) = S::answer(&node.layer, Begins);
            let locals = locals(&mut function, lane, node.places);
            let row = Row {
                lane,
                places: node.places,
                held: Holds::Locals(locals.clone()),
            };
            row.load(&mut function, &locals, state, at.start);
            rows.insert(*id, row);
            cuts.push((*id, at.start, locals, part));
        }
    }
    let heard = blocks.outputs.rows.iter().map(|(id, _)| *id);
    let given = cuts.iter().filter_map(|(.., part)| *part);
    let steps = order::steps(table, heard.chain(given));
    let worked = steps.iter().filter_map(|step| match step {
        Step::Layer(id) => Some(*id),
        Step::When(..) | Step::Close => None,
    });
    let worked: BTreeSet<Id> = worked.collect();
    for (at, node) in table.nodes.iter().enumerate() {
        let id = Id(at);
        let (lane, before) = S::answer(&node.layer, Begins);
        let held = match (node.shape(), before) {
            (_, Before::First(_)) => continue,
            (_, Before::Constant(value)) => Holds::Constant(value),
            (_, Before::Nothing) if !worked.contains(&id) => continue,
            (Shape::Each(one), Before::Nothing) => match (&rows[&one].held, width(node.places)) {
                (one @ Holds::Constant(_), _) | (one, Width::One) => one.clone(),
                (Holds::Each(_) | Holds::Locals(_), Width::Lanes) => {
                    Holds::Each(function.local(lane, Width::Lanes))
                }
            },
            (
                Shape::Is
                | Shape::Input
                | Shape::Choose { .. }
                | Shape::Earlier(_)
                | Shape::Operation
                | Shape::Output { .. },
                Before::Nothing,
            ) => Holds::Locals(locals(&mut function, lane, node.places)),
        };
        let places = node.places;
        rows.insert(id, Row { lane, places, held });
    }

    function.repeat(ticks, |function| {
        for step in steps {
            match step {
                Step::When(truth, holds) => {
                    rows[&truth].get(function, 0);
                    if !holds {
                        function.write(bytes::I32_IS_ZERO);
                    }
                    function.open();
                }
                Step::Close => function.close(),
                Step::Layer(id) => layer(table, id, function, &rows, input, &blocks.inputs),
            }
        }
        for (id, at) in &blocks.outputs.rows {
            rows[id].store(function, output, *at);
        }
        // All of them are on the stack before one is set, so a delay of a delay takes the value of the tick before.
        let mut takes: Vec<Local> = vec![];
        for (_, _, locals, part) in &cuts {
            if let Some(part) = part {
                takes.extend(locals);
                for vector in 0..locals.len() {
                    rows[part].get(function, vector);
                }
            }
        }
        for local in takes.into_iter().rev() {
            function.set(local);
        }
        for (address, record) in [(input, &blocks.inputs), (output, &blocks.outputs)] {
            function.get(address);
            function.i32(i32::try_from(record.size).expect("a record is less than a memory"));
            function.write(bytes::I32_ADD);
            function.set(address);
        }
    });
    for (id, at, _, part) in &cuts {
        if part.is_some() {
            rows[id].store(&mut function, state, *at);
        }
    }
    function
}

/// The instructions that give a layer its value in this tick.
fn layer<S: Compiles>(
    table: &Table<S>,
    id: Id,
    function: &mut Function,
    rows: &BTreeMap<Id, Row>,
    input: Local,
    record: &Record,
) {
    let row = &rows[&id];
    let node = table.node(id);
    let locals: &[Local] = match (&row.held, node.shape()) {
        // What it holds is a constant, or the value of its one part.
        (Holds::Constant(_), _) => &[],
        (_, Shape::Each(_)) if width(row.places) == Width::One => &[],
        (Holds::Each(local), _) => std::slice::from_ref(local),
        (Holds::Locals(locals), _) => locals,
    };
    if let Some((_, at)) = record.rows.iter().find(|(input, _)| *input == id) {
        row.load(function, locals, input, *at);
        return;
    }
    for (vector, local) in locals.iter().enumerate() {
        let mut code = Code {
            function,
            rows,
            width: width(row.places),
            vector,
        };
        S::answer(&node.layer, &mut code);
        function.set(*local);
    }
}
