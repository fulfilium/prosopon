//! A circuit as a WebAssembly module, which plays blocks of ticks.
//!
//! It computes what the [run](crate::Circuit::start) computes. A layer is a local variable that holds what the run holds in
//! its row, unless that is a constant or a copy. A tick is one round of a loop: each layer after its parts, and then each
//! delay and each crossing takes the value of its part, all at once.
//!
//! A row of more than eight places is worked out in a loop over its places, eight in a round, and so is a row that another
//! one hears in runs of its places. Such layers with one number of places share a loop where they can, so the locals hold
//! eight places of each. What another loop hears goes through memory. A layer that joins runs of whole eights is worked out
//! in the loop over the places that it joins, which stops at the end of each run. A loop that hears the owners of long runs
//! stops at these too, and reads what an owner has once for the places up to the next stop.
//!
//! A loop asks a truth of the whole circuit once, and a truth of an owner once for each run, where the answer saves work, and
//! has its code written for each answer: see [`versions`]. Where the answer leaves nothing to work out, the loop goes past the
//! run.
//!
//! Where the runs of a row begin and end, and which run a place belongs to, stand in tables that the module writes into its
//! memory once.
//!
//! A layer that is heard only through one side of a choice is worked out only when the choice hears that side. For a truth of
//! several places that is when one of them does, or one of the eight that a loop is at, if the side is dear enough for a
//! test.

mod block;
pub(crate) mod bytes;
pub(crate) mod order;
pub(crate) mod versions;

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::iter;
use std::ops::Range;

pub use bytes::{Both, Instruction, Lane, Local, Width};
use bytes::{Count, EIGHT, Function, VECTOR};
use clocked::Clock;
use order::{Order, Stretches};

use crate::change::Change;
use crate::circuit::{Circuit, ClockName, Face, Faces, Node, Table, Values};
use crate::layer::{All, At, Id, Layer, Shape};
use crate::run::Runs;
use crate::set::{Answers, Ask, Kind, Question, Set};
use crate::spans::Lengths;
use crate::store::Store;

/// What the compiler asks of a kind: which value of WebAssembly it is. It is a truth, an `f32` or an `f64`, because these
/// are the lanes that there are.
pub trait Held {
    const LANE: Lane;

    /// A value as it stands in memory, in as many bytes as its [`Lane`] has, the lowest first. A truth is 0 or 1.
    fn bytes(&self) -> Vec<u8>;

    /// The value whose [`bytes`](Self::bytes) these begin with.
    fn of(bytes: &[u8]) -> Self;
}

impl Held for bool {
    const LANE: Lane = Lane::Truth;

    fn bytes(&self) -> Vec<u8> {
        i32::from(*self).to_le_bytes().to_vec()
    }

    fn of(bytes: &[u8]) -> Self {
        bytes[..Lane::Truth.size()].iter().any(|byte| *byte != 0)
    }
}

/// What the compiler asks of an operation: the instructions that leave its value on the stack. It is the value that the
/// operation gives in Rust.
pub trait Coded {
    fn code(&self, code: &mut Code<'_>);
}

/// A set whose circuits compile: each kind is [`Held`], each operation is [`Coded`], and the circuits run too, because the
/// compiler works out what is constant while a run of places rests.
pub trait Compiles:
    Runs
    + Answers<Begins>
    + for<'a, 'b> Answers<&'b mut Code<'a>>
    + for<'a> Answers<Blank<'a, Self>>
    + for<'a> Answers<Taken<'a, Self>>
    + for<'a> Answers<Laid<'a, Self>>
{
}

impl<S> Compiles for S where
    S: Runs
        + Answers<Begins>
        + for<'a, 'b> Answers<&'b mut Code<'a>>
        + for<'a> Answers<Blank<'a, S>>
        + for<'a> Answers<Taken<'a, S>>
        + for<'a> Answers<Laid<'a, S>>
{
}

/// A circuit compiled.
///
/// The module exports its memory as `memory`, and a function for each clock of the circuit, by its number in `clocks`. All
/// of them share the state, so a caller gives the order of the ticks of several clocks as the order of its calls. Each
/// function takes the address of a block of inputs, that of a block of outputs, and a number of ticks of its clock. A block
/// has a record for each tick, and a [`Record`] says what stands in one.
///
/// The memory begins with the state, and then come tables that never change and the rows that a tick keeps for itself. A
/// caller puts its blocks after them, from `free` on, at multiples of 16, and makes the memory larger for them.
///
/// It keeps the faces of the circuit, so [`write`](Self::write) and [`read`](Self::read) go between the values of a face and
/// the bytes of a tick:
///
/// ```
/// use circuits::{On, numbers::Circuit};
/// struct Sound;
/// impl clocked::Clock for Sound {}
///
/// let louder = Circuit::<On<Sound, (f32, f32), f32>>::new("louder", (("x", "by"), "out"), |_, (x, by)| x * by);
/// let compiled = louder.compile();
/// let mut tick = vec![0; compiled.clocks[0].inputs.size];
/// compiled.write::<Sound, _>((2.0, 3.0), &mut tick);
/// assert_eq!(tick, [2.0_f32, 3.0].map(f32::to_le_bytes).concat());
///
/// // The module leaves the outputs of a tick. These bytes stand in for it.
/// assert_eq!(compiled.read::<Sound, _>(&6.0_f32.to_le_bytes()), 6.0);
/// ```
///
/// A clock that the circuit does not have is refused:
///
/// ```compile_fail,E0277
/// # use circuits::{On, numbers::Circuit};
/// # struct Sound;
/// # struct Frame;
/// # impl clocked::Clock for Sound {}
/// # impl clocked::Clock for Frame {}
/// let same = Circuit::<On<Sound, f32, f32>>::new("same", ("x", "out"), |_, x| x);
/// same.compile().write::<Frame, _>(1.0, &mut [0; 4]);
/// ```
pub struct Compiled<S: Set, F: Faces<S>> {
    /// Written out, as the module is of it.
    circuit: Circuit<S, F>,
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

impl<S: Compiles, F: Faces<S>> Compiled<S, F> {
    /// Puts `input` into the first bytes of `tick`, as the module takes it at a tick of the clock `C`. It leaves the bytes
    /// between the rows and after the places of a row, which say nothing. A block of many ticks has one every [`inputs.size`](Record::size) bytes.
    ///
    /// # Panics
    /// When `tick` is too short.
    pub fn write<C: Clock, P>(&self, input: F::Input, tick: &mut [u8])
    where
        F: Face<S, C, P>,
    {
        let record = &self.blocks::<C>().inputs;
        let mut store = Store::bare(self.circuit.layers().count());
        for &(id, ..) in &record.rows {
            let node = self.circuit.layer(id);
            let blank = Blank {
                store: &mut store,
                id,
                places: node.places,
            };
            S::answer(&node.layer, blank);
        }
        input.put(F::into(&self.circuit.ports.0), &mut store);
        for &(id, at, _) in &record.rows {
            let tick = &mut tick[at..];
            let laid = Laid {
                store: &store,
                id,
                tick,
            };
            S::answer(&self.circuit.layer(id).layer, laid);
        }
    }

    /// What the module left in the bytes of a tick of the clock `C`, one every [`outputs.size`](Record::size) bytes of a
    /// block.
    ///
    /// # Panics
    /// When `tick` is too short.
    #[must_use]
    pub fn read<C: Clock, P>(&self, tick: &[u8]) -> F::Output
    where
        F: Face<S, C, P>,
    {
        let store = self.store(&self.blocks::<C>().outputs, tick);
        F::Output::get(F::from(&self.circuit.ports.1), &store)
    }

    fn blocks<C: Clock>(&self) -> &Blocks {
        let clock = ClockName::of::<C>();
        let blocks = self.clocks.iter().find(|blocks| blocks.clock == clock);
        blocks.expect("the compiler gives each face its clock")
    }

    /// The rows of a record, out of the bytes of a tick.
    fn store(&self, record: &Record, tick: &[u8]) -> Store<S> {
        let mut store = Store::bare(self.circuit.layers().count());
        for &(id, at, _) in &record.rows {
            let node = self.circuit.layer(id);
            let taken = Taken {
                store: &mut store,
                id,
                places: node.places,
                tick: &tick[at..],
            };
            S::answer(&node.layer, taken);
        }
        store
    }
}

/// A row for a value to be put into.
#[doc(hidden)]
pub struct Blank<'a, S: Set> {
    store: &'a mut Store<S>,
    id: Id,
    places: usize,
}

impl<S: Set> Question<S> for Blank<'_, S> {
    type Answer = ();
}

impl<S: Set, K: Kind<S> + Default> Ask<S, K> for Blank<'_, S> {
    fn ask(self, _: &Layer<S, K>) {
        self.store
            .give(self.id, iter::repeat_n(K::default(), self.places));
    }
}

/// A row out of the bytes of a tick.
#[doc(hidden)]
pub struct Taken<'a, S: Set> {
    store: &'a mut Store<S>,
    id: Id,
    places: usize,
    tick: &'a [u8],
}

impl<S: Set> Question<S> for Taken<'_, S> {
    type Answer = ();
}

impl<S: Set, K: Kind<S> + Held> Ask<S, K> for Taken<'_, S> {
    fn ask(self, _: &Layer<S, K>) {
        let values = self.tick.chunks_exact(K::LANE.size()).take(self.places);
        assert!(values.len() == self.places, "the tick is too short");
        self.store.give(self.id, values.map(K::of));
    }
}

/// A row into the bytes of a tick.
#[doc(hidden)]
pub struct Laid<'a, S: Set> {
    store: &'a Store<S>,
    id: Id,
    tick: &'a mut [u8],
}

impl<S: Set> Question<S> for Laid<'_, S> {
    type Answer = ();
}

impl<S: Set, K: Kind<S> + Held> Ask<S, K> for Laid<'_, S> {
    fn ask(self, _: &Layer<S, K>) {
        let size = K::LANE.size();
        for (place, value) in self.store.row(&At::<K>::new(self.id)).iter().enumerate() {
            self.tick[place * size..][..size].copy_from_slice(&value.bytes());
        }
    }
}

/// The rows of a tick, one after another. A truth is 0 or 1 in four bytes and another value is as Rust has it, the lowest
/// byte first. A row of several places begins at a multiple of 16 and has whole vectors, and a row of more than eight has
/// whole groups of eight places, so it may end with places that say nothing.
#[derive(Default)]
pub struct Record {
    /// Each layer of the circuit [written out](Circuit::written_out) with the byte at which its row begins and the lane of
    /// its places, in the order of the inputs or the outputs.
    pub rows: Vec<(Id, usize, Lane)>,
    /// From one record to the next.
    pub size: usize,
}

impl Record {
    fn new(rows: impl Iterator<Item = (Id, Lane, usize)>) -> Self {
        let mut record = Record::default();
        let mut largest = 1;
        for (id, lane, places) in rows {
            let Range { start, end } = row(lane, places, record.size);
            record.rows.push((id, start, lane));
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
            | Layer::Each(..)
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
    /// The same vector for each of its vectors, or for those of the run that a loop is in.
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

    /// Whether another row with `places` that is this one along runs holds it without an instruction.
    fn is_each(&self, places: usize) -> bool {
        matches!(self.held, Holds::Constant(_) | Holds::Each(_)) || (self.places, places) == (1, 1)
    }

    fn get(&self, function: &mut Function, vector: usize) {
        match &self.held {
            Holds::Constant(bytes) => function.constant(self.lane, width(self.places), bytes),
            Holds::Each(local) => function.get(*local),
            Holds::Locals(locals) | Holds::Memory(_, locals) => function.get(locals[vector]),
        }
    }

    /// Its first place, and with it the others.
    fn value(&self) -> Value {
        match &self.held {
            Holds::Constant(bytes) => Value::Constant(bytes.clone()),
            Holds::Each(local) => Value::Each(*local),
            Holds::Locals(locals) if self.places == 1 => Value::One(locals[0]),
            Holds::Locals(locals) => Value::Lanes(locals.clone()),
            Holds::Memory(row, _) => Value::Memory(*row),
        }
    }

    /// Whether some place of a row of truths, or of the eight that a loop is at, has the truth `holds`. The lanes after the
    /// last place count too, so this may say yes when no place has it.
    fn some(&self, function: &mut Function, holds: bool) {
        let (join, some) = match (width(self.places), holds) {
            (Width::One, true) => (bytes::V128_OR, &[][..]),
            (Width::One, false) => (bytes::V128_AND, &[bytes::I32_IS_ZERO][..]),
            (Width::Lanes, true) => (bytes::V128_OR, &[bytes::V128_ANY][..]),
            (Width::Lanes, false) => (bytes::V128_AND, &[bytes::I32X4_ALL, bytes::I32_IS_ZERO][..]),
        };
        self.get(function, 0);
        for vector in 1..self.vectors() {
            self.get(function, vector);
            function.write(join);
        }
        for instruction in some {
            function.write(*instruction);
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

/// The tables of a module, each with where it stands in memory. A table is a row of whole numbers in four bytes each.
type Tables = BTreeMap<Vec<usize>, usize>;

/// Where the run of each of `places` places begins, and last where the last one ends. A loop may go some places past the
/// last run, to a multiple of eight. These hear the last run again when all are of one length, and else nothing. With no
/// places no round of a loop looks here.
fn begins(runs: &Lengths, places: usize) -> Vec<usize> {
    let last = runs.run(places.saturating_sub(1));
    let past = runs.length().map_or(last.end, |_| last.start);
    let past = iter::repeat_n(past, places.next_multiple_of(EIGHT) + 1 - places);
    (0..places)
        .map(|run| runs.run(run).start)
        .chain(past)
        .collect()
}

/// Whether a table says its own places, so that nobody has to look there.
fn counts(table: &[usize]) -> bool {
    table.iter().copied().eq(0..table.len())
}

/// How many places at a time, up to eight, belong to one run wherever a loop is, and the run of each so many. The places
/// after the last belong to the last run.
fn owners(runs: &Lengths, places: usize) -> (usize, Vec<usize>) {
    let ends = |grain: &usize| runs.ends.iter().all(|end| end.is_multiple_of(*grain));
    let grain = [EIGHT, 4, 2].into_iter().find(ends).unwrap_or(1);
    let all = (0..places.next_multiple_of(EIGHT)).step_by(grain);
    let owners = all.map(|place| runs.owner(place.min(places - 1)));
    (grain, owners.collect())
}

/// The tables that the instructions look up, from `after` on, and where they end.
fn tables<S: Set>(
    table: &Table<S>,
    sizes: &BTreeSet<usize>,
    orders: &[Order],
    after: usize,
) -> (Tables, usize) {
    let mut all = vec![];
    for (at, node) in table.nodes.iter().enumerate() {
        let id = Id(at);
        let is_owned = |order: &Order| order.owned.contains_key(&id);
        // One place alone hears the first run, and where that is needs no table. A loop has those of the runs that it stops for.
        if node.places == 1
            || order::spread(table, id)
            || order::joined_runs(table, sizes, id).is_some()
            || orders.iter().any(is_owned)
        {
            continue;
        }
        let runs = table.hears(id).into_iter().filter_map(|(_, runs)| runs);
        all.extend(runs.map(|runs| match node.shape() {
            Shape::Each(..) => owners(&runs, node.places).1,
            Shape::Is
            | Shape::Input
            | Shape::Choose { .. }
            | Shape::Earlier(_)
            | Shape::Operation
            | Shape::Output { .. } => begins(&runs, node.places),
        }));
    }
    for order in orders {
        for looped in order.loops() {
            let maps = order.maps(table, looped);
            if let Some(stretches) = Stretches::new(looped.places, maps.iter()) {
                let runs = maps.iter().map(|runs| stretches.runs(runs));
                all.extend(runs.filter(|runs| !counts(runs)));
                all.push(stretches.ends);
            }
        }
    }
    let (mut tables, mut end) = (Tables::new(), after);
    for rows in all {
        let size = rows.len() * Lane::Truth.size();
        if let Entry::Vacant(place) = tables.entry(rows) {
            place.insert(end);
            end += size;
        }
    }
    (tables, end)
}

/// The places of a part from one on.
#[derive(Clone)]
enum Value {
    /// The same bytes in each place.
    Constant(Vec<u8>),
    /// The one place that there is.
    One(Local),
    /// The same vector for each of its vectors.
    Each(Local),
    /// The vectors of eight places at most.
    Lanes(Vec<Local>),
    Memory(Address),
}

impl Value {
    /// The value `place` places further.
    fn get(&self, function: &mut Function, lane: Lane, place: usize) {
        match self {
            Value::Constant(bytes) => function.constant(lane, Width::One, bytes),
            Value::One(local) => function.get(*local),
            Value::Each(local) => {
                function.get(*local);
                function.extract(lane, 0);
            }
            Value::Lanes(locals) => {
                function.get(locals[place / lane.count()]);
                function.extract(lane, place % lane.count());
            }
            Value::Memory(Address { base, offset }) => {
                let offset = offset + place * lane.size();
                function.load(lane, Width::One, *base, offset);
            }
        }
    }

    /// The value that many places further, when a loop goes over the places from this one on.
    fn at(&self, function: &mut Function, place: Local, lane: Lane) -> Self {
        match self {
            Value::Constant(bytes) => Value::Constant(bytes.clone()),
            Value::One(local) => Value::One(*local),
            Value::Each(local) => Value::Each(*local),
            // It is not more than the eight places of one round.
            Value::Lanes(locals) => Value::Lanes(locals.clone()),
            Value::Memory(address) => Value::Memory(address.at(function, place, lane)),
        }
    }

    /// A vector of the eight places from this one on.
    fn eight(&self, function: &mut Function, lane: Lane, vector: usize) {
        match self {
            Value::Constant(bytes) => function.constant(lane, Width::Lanes, bytes),
            Value::One(local) => {
                function.get(*local);
                function.fill(lane);
            }
            Value::Each(local) => function.get(*local),
            Value::Lanes(locals) => function.get(locals[vector]),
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
    tables: &'a Tables,
    width: Width,
    /// How many places the layer has.
    places: usize,
    /// The first place of the eight that a loop is at.
    first: Local,
    /// Which vector of the eight, or which place when the instructions are for one.
    vector: usize,
    joining: Joining<'a>,
}

/// Who goes over the places that [`Code::all`] joins.
enum Joining<'a> {
    Itself,
    /// A loop does, and the instructions are for one stage of it. The lanes are those of each `all` of the operation, the next
    /// one first. An `all` puts its lanes last again, so they are in order for the next stage.
    Loop(Stage, &'a mut VecDeque<Vec<Local>>),
}

#[derive(Clone, Copy)]
enum Stage {
    Begin,
    /// The eight places of a round come to the lanes. The value of the operation says nothing.
    Round,
    /// The operation has its value for a run, and the lanes begin again.
    End,
}

/// Sets each lane of these vectors to a value.
fn set_each<K: Held>(function: &mut Function, lanes: &[Local], value: &K) {
    for lane in lanes {
        function.constant(K::LANE, Width::Lanes, &value.bytes());
        function.set(*lane);
    }
}

/// Joins eight places, which `vector` gives, to eight lanes.
fn join_eight(
    function: &mut Function,
    lanes: &[Local],
    join: Both,
    vector: impl Fn(&mut Function, usize),
) {
    for (at, lane) in lanes.iter().enumerate() {
        function.get(*lane);
        vector(function, at);
        function.write(join.lanes);
        function.set(*lane);
    }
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
        self.row(&part, self.vector);
    }

    /// The values in these places of a part whose lanes are half as wide. They come in the low half of a vector.
    pub fn low<K>(&mut self, part: At<K>) {
        match self.width {
            Width::One => self.at(part),
            Width::Lanes => {
                self.row(&part, self.vector / 2);
                if self.vector % 2 == 1 {
                    self.row(&part, self.vector / 2);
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
                        joining: Joining::Itself,
                        ..*self
                    });
                }
                self.function.shuffle(both);
            }
        }
    }

    /// One vector of a part, or its value when it has one place. After the last vector comes the last again.
    fn row<K, Heard>(&mut self, part: &At<K, Heard>, vector: usize) {
        let row = &self.rows[&part.id()];
        row.get(self.function, vector.min(row.vectors() - 1));
    }

    /// The places of a part that a place of the operation hears, joined to one value. The place `n` of them goes to the lane
    /// `n % 8`, and then the lanes are joined from the first on. `nothing` is the value that joined to another leaves it.
    pub fn all<K: Held>(&mut self, part: &All<K>, nothing: &K, join: Both) {
        if part.runs().are_single() {
            return self.row(part, self.vector);
        }
        let (stage, lanes) = match &mut self.joining {
            Joining::Itself => {
                return self.lanes(K::LANE, |code| code.joined(part, nothing, join));
            }
            Joining::Loop(stage, all) => {
                let next = all.pop_front();
                let lanes = next.unwrap_or_else(|| locals(self.function, K::LANE, EIGHT));
                all.push_back(lanes.clone());
                (*stage, lanes)
            }
        };
        match stage {
            Stage::Begin => {
                set_each(self.function, &lanes, nothing);
                self.constant(nothing);
            }
            Stage::Round => {
                let row = &self.rows[&part.id()];
                join_eight(self.function, &lanes, join, |function, vector| {
                    row.get(function, vector);
                });
                self.constant(nothing);
            }
            Stage::End => {
                self.equal(&Value::Lanes(lanes.clone()), EIGHT, nothing, join);
                set_each(self.function, &lanes, nothing);
            }
        }
    }

    fn joined<K: Held>(&mut self, part: &All<K>, nothing: &K, join: Both) {
        let runs = part.runs();
        let row = self.value(part);
        if self.places == 1 {
            return self.equal(&row, runs.places(), nothing, join);
        }
        let begins = begins(runs, self.places);
        let begin = self.entry(&begins, 1, self.vector);
        let from = row.at(self.function, begin, K::LANE);
        if let Some(length) = runs.length() {
            return self.equal(&from, length, nothing, join);
        }
        let end = self.entry(&begins, 1, self.vector + 1);
        self.get(end);
        self.get(begin);
        self.write(bytes::I32_SUBTRACT);
        let length = self.keep(Lane::Truth, Width::One);
        self.unequal(&from, length, runs, nothing, join);
    }

    /// The `length` places from one on, joined.
    fn equal<K: Held>(&mut self, from: &Value, length: usize, nothing: &K, join: Both) {
        if length == 0 {
            return self.constant(nothing);
        }
        let whole = if length > EIGHT {
            length / EIGHT * EIGHT
        } else {
            0
        };
        let lanes = (whole > 0).then(|| self.whole(from, whole, nothing, join));
        for at in 0..length.min(EIGHT) {
            if let Some(lanes) = &lanes {
                lanes.get(self.function, K::LANE, at);
            }
            for (n, place) in (whole + at..length).step_by(EIGHT).enumerate() {
                from.get(self.function, K::LANE, place);
                if n > 0 || lanes.is_some() {
                    self.write(join.one);
                }
            }
            if at > 0 {
                self.write(join.one);
            }
        }
    }

    /// The places from one on, joined, as many as `length` has. It is the length of one of `runs`.
    fn unequal<K: Held>(
        &mut self,
        from: &Value,
        length: Local,
        runs: &Lengths,
        nothing: &K,
        join: Both,
    ) {
        let longest = runs.lengths().max().unwrap_or(0);
        let mut left = (length, from.clone(), longest);
        let mut lanes = Value::Constant(nothing.bytes());
        if longest >= EIGHT {
            let whole = self.masked(length, !7);
            lanes = self.whole(from, whole, nothing, join);
            let from = from.at(self.function, whole, K::LANE);
            left = (self.masked(length, 7), from, EIGHT - 1);
        }
        let (left, from, most) = left;
        for at in 0..longest.min(EIGHT) {
            lanes.get(self.function, K::LANE, at);
            if at < most {
                let lane = self.keep(K::LANE, Width::One);
                self.function.size(at);
                self.get(left);
                self.write(bytes::I32_BELOW);
                self.when(|code| {
                    code.get(lane);
                    from.get(code.function, K::LANE, at);
                    code.write(join.one);
                    code.set(lane);
                });
                self.get(lane);
            }
            if at > 0 {
                self.write(join.one);
            }
        }
    }

    fn masked(&mut self, count: Local, mask: i32) -> Local {
        self.get(count);
        self.i32(mask);
        self.write(bytes::I32_AND);
        self.keep(Lane::Truth, Width::One)
    }

    /// The eight lanes of so many places from one on. The number is a multiple of eight.
    fn whole<K: Held>(
        &mut self,
        from: &Value,
        places: impl Into<Count>,
        nothing: &K,
        join: Both,
    ) -> Value {
        let lanes = locals(self.function, K::LANE, EIGHT);
        set_each(self.function, &lanes, nothing);
        self.function.over(places, |function, place| {
            let from = from.at(function, place, K::LANE);
            join_eight(function, &lanes, join, |function, vector| {
                from.eight(function, K::LANE, vector);
            });
        });
        Value::Lanes(lanes)
    }

    /// What a table says of the so many places that the layer's place `at` of the eight is among, or of `at` itself when
    /// `grain` is 1.
    fn entry(&mut self, table: &Vec<usize>, grain: usize, at: usize) -> Local {
        let size = Lane::Truth.size();
        let from = self.function.local(Lane::Truth, Width::One);
        self.get(self.first);
        self.function.size(size);
        self.write(bytes::I32_MULTIPLY);
        self.function.size(grain);
        self.write(bytes::I32_DIVIDE);
        self.set(from);
        let offset = self.tables[table] + at / grain * size;
        self.function.load(Lane::Truth, Width::One, from, offset);
        self.keep(Lane::Truth, Width::One)
    }

    /// The first place of a part, and with it the others.
    fn value<K, Heard>(&self, part: &At<K, Heard>) -> Value {
        self.rows[&part.id()].value()
    }

    /// The value that a part has for the run of each of these places.
    fn along<K: Held>(&mut self, part: At<K>, runs: &Lengths) {
        let row = self.value(&part);
        if self.places == 1 {
            return row.get(self.function, K::LANE, runs.owner(0));
        }
        let (grain, owners) = owners(runs, self.places);
        let count = K::LANE.count();
        let get = |code: &mut Code<'_>, at| {
            let owner = code.entry(&owners, grain, at);
            let value = row.at(code.function, owner, K::LANE);
            value.get(code.function, K::LANE, 0);
        };
        if grain >= count {
            get(self, self.vector * count);
            self.function.fill(K::LANE);
        } else {
            self.lanes(K::LANE, |code| get(code, code.vector));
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
                    tables,
                    places,
                    first,
                    ..
                } = *self;
                self.function.gather(lane, |function, at| {
                    code(&mut Code {
                        function,
                        rows,
                        tables,
                        width: Width::One,
                        places,
                        first,
                        vector: vector + at,
                        joining: Joining::Itself,
                    });
                });
            }
        }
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
                // Such a truth is one that the loop asked.
                if let Holds::Constant(when) = &self.rows[&when.id()].held {
                    return self.at(if bool::of(when) { *then } else { *otherwise });
                }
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
            Layer::Each(one, runs) => {
                if runs.are_single() {
                    self.at(*one);
                } else if self.rows[&one.id()].places == 1 {
                    self.at(*one);
                    self.function.fill(K::LANE);
                } else {
                    self.along(*one, runs);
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
    pub fn compile(&self) -> Compiled<S, F> {
        let circuit = self.written_out();
        let table = &circuit.definition.table;
        let sizes = sizes(table);
        let kind = |id: Id| {
            let (lane, _) = S::answer(&table.node(id).layer, Begins);
            (id, lane, table.node(id).places)
        };
        let mut kept = vec![];
        let mut state = vec![];
        let (mut begin, []) = Function::new();
        let zero = begin.local(Lane::Truth, Width::One);
        for (id, lane, at, first) in remembered(table) {
            let places = table.node(id).places;
            state.resize(at.start, 0);
            state.extend(first.iter().cycle().take(at.len()));
            // A memory is all zeros before it is filled.
            if first.iter().any(|byte| *byte != 0) {
                let begins = Row {
                    lane,
                    places,
                    held: Holds::Constant(first),
                };
                let to = Address {
                    base: zero,
                    offset: at.start,
                };
                match places {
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
        let orders: Vec<_> = clocks
            .iter()
            .map(|blocks| Order::new(&circuit.definition, &sizes, blocks.clock))
            .collect();
        let (tables, after) = tables(table, &sizes, &orders, state.len());
        // Each function begins its rows after the tables, because no function needs them after a tick.
        let mut free = after;
        let mut functions = vec![];
        for (at, (blocks, order)) in clocks.iter().zip(&orders).enumerate() {
            let (function, end) = block::block(table, &sizes, &tables, &kept, after, blocks, order);
            functions.push((at.to_string(), function));
            free = free.max(end);
        }
        let bytes = bytes::module(free, begin, functions, &tables);
        Compiled {
            circuit,
            bytes,
            state,
            free: free.next_multiple_of(VECTOR),
            kept,
            clocks,
        }
    }
}

/// Each delay and each crossing, with where its row stands in the state and the value that it begins with.
fn remembered<S: Compiles>(table: &Table<S>) -> Vec<(Id, Lane, Range<usize>, Vec<u8>)> {
    let mut after = 0;
    let row_of = |(at, node): (usize, &Node<S>)| match S::answer(&node.layer, Begins) {
        (lane, Before::First(first)) => {
            let row = row(lane, node.places, after);
            after = row.end;
            Some((Id(at), lane, row, first))
        }
        (_, Before::Constant(_) | Before::Nothing) => None,
    };
    let nodes = table.nodes.iter().enumerate();
    nodes.filter_map(row_of).collect()
}

impl<S: Compiles, F: Faces<S>> Change<S, F> {
    /// What goes from the state of the old module into that of the new one: for each delay and each crossing that
    /// [goes on](Change::kept), its bytes in `old.compile()` and its bytes in `new.compile()`, as many. The others begin, so
    /// the new module has its own [`state`](Compiled::state) before. Between two blocks that is the whole change: after it
    /// the new module plays what [`run`](Change::run) gives.
    #[must_use]
    pub fn rows(&self) -> Vec<(Range<usize>, Range<usize>)> {
        let stand = |circuit: &Circuit<S, F>| -> BTreeMap<Id, Range<usize>> {
            let rows = remembered(&circuit.written_out().table).into_iter();
            rows.map(|(id, _, at, _)| (id, at)).collect()
        };
        let (old, new) = (stand(&self.old), stand(&self.new));
        let kept = self.kept().into_iter();
        kept.map(|(id, was)| (old[&was].clone(), new[&id].clone()))
            .collect()
    }
}

/// The numbers of places whose rows a loop works out and memory keeps: those above eight, and those of a row that hears
/// another in runs, and of that other.
pub(crate) fn sizes<S: Set>(table: &Table<S>) -> BTreeSet<usize> {
    let places = |id: Id| table.node(id).places;
    let mut sizes = BTreeSet::new();
    for id in (0..table.nodes.len()).map(Id) {
        sizes.extend(Some(places(id)).filter(|places| *places > EIGHT));
        for (part, runs) in table.hears(id) {
            if runs.is_some() && places(part) != 1 && places(id) != 1 {
                sizes.extend([places(part), places(id)]);
            }
        }
    }
    sizes
}
