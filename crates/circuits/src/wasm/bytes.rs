//! The bytes of a WebAssembly module: the instructions that the compiler uses, and the sections of a module with a memory
//! and some functions. The numbers are those of the WebAssembly specification, "Binary Format".

use std::collections::BTreeMap;

/// An instruction that says nothing beside itself.
#[derive(Clone, Copy)]
pub enum Instruction {
    Plain(u8),
    Saturating(u8),
    Vector(u8),
}

/// One instruction in its two forms: on one value, and on the lanes of a vector.
#[derive(Clone, Copy)]
pub struct Both {
    pub one: Instruction,
    pub lanes: Instruction,
}

impl Both {
    /// By their numbers.
    #[must_use]
    pub const fn new(one: u8, lanes: u8) -> Self {
        Both {
            one: Instruction::Plain(one),
            lanes: Instruction::Vector(lanes),
        }
    }
}

pub const SELECT: Both = Both::new(0x1b, 0x52);

pub const I32_IS_ZERO: Instruction = Instruction::Plain(0x45);
pub const DROP: Instruction = Instruction::Plain(0x1a);
pub const I32_DIFFERS: Instruction = Instruction::Plain(0x47);
pub const I32_ADD: Instruction = Instruction::Plain(0x6a);
pub const I32_SUBTRACT: Instruction = Instruction::Plain(0x6b);
pub const I32_MULTIPLY: Instruction = Instruction::Plain(0x6c);
pub const I32_DIVIDE: Instruction = Instruction::Plain(0x6e);
pub const I32_BELOW: Instruction = Instruction::Plain(0x49);
pub const I32_AND: Instruction = Instruction::Plain(0x71);
pub const V128_AND: Instruction = Instruction::Vector(0x4e);
pub const V128_OR: Instruction = Instruction::Vector(0x50);
pub const V128_ANY: Instruction = Instruction::Vector(0x53);
pub const I32X4_ALL: Instruction = Instruction::Vector(0xa3);
const I32X4_NEGATE: Instruction = Instruction::Vector(0xa1);
/// Each of the two low lanes in twice as many bits.
pub const I64X2_OF_I32X4: Instruction = Instruction::Vector(0xc7);

/// The size of a vector, and what a row of several places begins at a multiple of.
pub const VECTOR: usize = 16;

/// What a value is in WebAssembly, in a local, in a lane of a vector and in memory.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lane {
    /// 0 or 1 alone and in memory. In a vector its lane is all zeros or all ones.
    Truth,
    F32,
    F64,
}

impl Lane {
    #[must_use]
    pub fn size(self) -> usize {
        match self {
            Lane::Truth | Lane::F32 => 4,
            Lane::F64 => 8,
        }
    }

    /// How many a vector has.
    #[must_use]
    pub fn count(self) -> usize {
        VECTOR / self.size()
    }

    fn of_value(self) -> u8 {
        match self {
            Lane::Truth => 0x7f,
            Lane::F32 => 0x7d,
            Lane::F64 => 0x7c,
        }
    }

    /// What loads one, stores one, makes a constant and fills a vector with one.
    fn instructions(self) -> (u8, u8, u8, u8) {
        match self {
            Lane::Truth => (0x28, 0x36, 0x41, 0x11),
            Lane::F32 => (0x2a, 0x38, 0x43, 0x13),
            Lane::F64 => (0x2b, 0x39, 0x44, 0x14),
        }
    }
}

/// How many places a value has: one, which is a value of WebAssembly, or a vector of them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Width {
    One,
    Lanes,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Local(u32);

/// How many places a round of a loop over the places of a row has.
pub const EIGHT: usize = 8;

/// How many places a loop goes over, a multiple of eight or up to the next one.
pub enum Count {
    Is(usize),
    In(Local),
}

impl From<usize> for Count {
    fn from(count: usize) -> Self {
        Count::Is(count)
    }
}

impl From<Local> for Count {
    fn from(count: Local) -> Self {
        Count::In(count)
    }
}

/// The body of a function while it is written.
pub struct Function {
    /// How many whole numbers of 32 bits it takes. They are its first locals.
    parameters: usize,
    code: Vec<u8>,
    locals: Vec<u8>,
    /// The locals that have been taken, and those that may be taken again, with their types.
    taken: Vec<(u8, Local)>,
    free: Vec<(u8, Local)>,
}

impl Function {
    pub fn new<const PARAMETERS: usize>() -> (Self, [Local; PARAMETERS]) {
        let function = Function {
            parameters: PARAMETERS,
            code: vec![],
            locals: vec![],
            taken: vec![],
            free: vec![],
        };
        (function, std::array::from_fn(|at| Local(whole(at))))
    }

    pub fn local(&mut self, lane: Lane, width: Width) -> Local {
        let kind = match width {
            Width::One => lane.of_value(),
            Width::Lanes => 0x7b,
        };
        let again = self.free.iter().rposition(|(free, _)| *free == kind);
        let local = again.map_or_else(
            || {
                self.locals.push(kind);
                Local(whole(self.parameters + self.locals.len() - 1))
            },
            |at| self.free.swap_remove(at).1,
        );
        self.taken.push((kind, local));
        local
    }

    /// A body whose locals nothing reads after it, so that the code after it may take them again. So the ways of a branch,
    /// which each have all their instructions, take about as many locals as one of them.
    pub fn aside(&mut self, body: impl FnOnce(&mut Self)) {
        let before = self.taken.len();
        body(self);
        self.free.extend(self.taken.drain(before..));
    }

    pub fn write(&mut self, instruction: Instruction) {
        match instruction {
            Instruction::Plain(code) => self.code.push(code),
            Instruction::Saturating(code) => {
                self.code.push(0xfc);
                unsigned(&mut self.code, code.into());
            }
            Instruction::Vector(code) => {
                self.code.push(0xfd);
                unsigned(&mut self.code, code.into());
            }
        }
    }

    pub fn get(&mut self, Local(at): Local) {
        self.code.push(0x20);
        unsigned(&mut self.code, at);
    }

    pub fn set(&mut self, Local(at): Local) {
        self.code.push(0x21);
        unsigned(&mut self.code, at);
    }

    pub fn tee(&mut self, Local(at): Local) {
        self.code.push(0x22);
        unsigned(&mut self.code, at);
    }

    pub fn i32(&mut self, value: i32) {
        self.code.push(0x41);
        signed(&mut self.code, value.into());
    }

    pub fn i64(&mut self, value: i64) {
        self.code.push(0x42);
        signed(&mut self.code, value);
    }

    pub fn vector(&mut self, bytes: [u8; VECTOR]) {
        self.write(Instruction::Vector(12));
        self.code.extend(bytes);
    }

    /// Takes bytes out of the two vectors before it: those of the first are 0 to 15, and those of the second the next.
    pub fn shuffle(&mut self, bytes: [u8; VECTOR]) {
        self.write(Instruction::Vector(13));
        self.code.extend(bytes);
    }

    /// The bytes of one value as they are in memory, as a value or in each lane.
    pub fn constant(&mut self, lane: Lane, width: Width, bytes: &[u8]) {
        match (width, lane) {
            (Width::One, Lane::Truth) => self.i32(i32::from(bytes[0])),
            (Width::One, Lane::F32 | Lane::F64) => {
                self.code.push(lane.instructions().2);
                self.code.extend(bytes);
            }
            (Width::Lanes, Lane::Truth) => self.vector([0u8.wrapping_sub(bytes[0]); VECTOR]),
            (Width::Lanes, Lane::F32 | Lane::F64) => {
                self.vector(std::array::from_fn(|at| bytes[at % bytes.len()]));
            }
        }
    }

    /// Puts the value before it in each lane.
    pub fn fill(&mut self, lane: Lane) {
        self.write(Instruction::Vector(lane.instructions().3));
        self.truths(lane, Width::Lanes);
    }

    /// The value of one lane of the vector before it.
    pub fn extract(&mut self, lane: Lane, at: usize) {
        self.write(Instruction::Vector(match lane {
            Lane::Truth => 0x1b,
            Lane::F32 => 0x1f,
            Lane::F64 => 0x21,
        }));
        self.code.push(byte(at));
        if lane == Lane::Truth {
            self.i32(1);
            self.write(I32_AND);
        }
    }

    /// The vector whose lanes are the values that `value` gives, one after another.
    pub fn gather(&mut self, lane: Lane, mut value: impl FnMut(&mut Self, usize)) {
        self.vector([0; VECTOR]);
        for at in 0..lane.count() {
            value(self, at);
            self.write(Instruction::Vector(match lane {
                Lane::Truth => 0x1c,
                Lane::F32 => 0x20,
                Lane::F64 => 0x22,
            }));
            self.code.push(byte(at));
        }
        self.truths(lane, Width::Lanes);
    }

    /// The address of a place of a row that begins at `address`.
    pub fn address(&mut self, address: Local, place: Local, lane: Lane) -> Local {
        let at = self.local(Lane::Truth, Width::One);
        self.get(address);
        self.get(place);
        self.size(lane.size());
        self.write(I32_MULTIPLY);
        self.write(I32_ADD);
        self.set(at);
        at
    }

    /// A number of places or bytes.
    pub fn size(&mut self, size: usize) {
        self.i32(i32::try_from(size).expect("it is less than a memory"));
    }

    pub fn load(&mut self, lane: Lane, width: Width, address: Local, offset: usize) {
        self.get(address);
        match width {
            Width::One => self.write(Instruction::Plain(lane.instructions().0)),
            Width::Lanes => self.write(Instruction::Vector(0)),
        }
        self.place(lane, width, offset);
        self.truths(lane, width);
    }

    pub fn store(
        &mut self,
        lane: Lane,
        width: Width,
        address: Local,
        offset: usize,
        value: impl FnOnce(&mut Self),
    ) {
        self.get(address);
        value(self);
        self.truths(lane, width);
        match width {
            Width::One => self.write(Instruction::Plain(lane.instructions().1)),
            Width::Lanes => self.write(Instruction::Vector(11)),
        }
        self.place(lane, width, offset);
    }

    /// From 0 and 1 to no ones and all ones, and back.
    fn truths(&mut self, lane: Lane, width: Width) {
        if (lane, width) == (Lane::Truth, Width::Lanes) {
            self.write(I32X4_NEGATE);
        }
    }

    fn place(&mut self, lane: Lane, width: Width, offset: usize) {
        let size = match width {
            Width::One => lane.size(),
            Width::Lanes => VECTOR,
        };
        unsigned(&mut self.code, size.ilog2());
        unsigned(&mut self.code, whole(offset));
    }

    /// `body`, when the truth before it holds.
    pub fn when(&mut self, body: impl FnOnce(&mut Self)) {
        self.open();
        body(self);
        self.close();
    }

    pub fn open(&mut self) {
        self.code.extend([0x04, 0x40]);
    }

    /// From here on it is what is done when the truth does not hold.
    pub fn otherwise(&mut self) {
        self.code.push(0x05);
    }

    pub fn close(&mut self) {
        self.code.push(0x0b);
    }

    /// `body`, as many times as the number in `times` says, which is then 0.
    pub fn repeat(&mut self, times: Local, body: impl FnOnce(&mut Self)) {
        self.get(times);
        self.when(|function| {
            function.again(|function| {
                body(function);
                function.get(times);
                function.i32(-1);
                function.write(I32_ADD);
                function.tee(times);
            });
        });
    }

    /// `body`, and once more as long as the truth that it leaves holds.
    fn again(&mut self, body: impl FnOnce(&mut Self)) {
        self.code.extend([0x03, 0x40]);
        body(self);
        self.code.extend([0x0d, 0]);
        self.close();
    }

    /// `body`, and once more as long as `place` has not come to `end`.
    pub fn until(&mut self, place: Local, end: impl Into<Count>, body: impl FnOnce(&mut Self)) {
        self.again(|function| {
            body(function);
            function.get(place);
            match end.into() {
                Count::Is(end) => function.size(end),
                Count::In(end) => function.get(end),
            }
            function.write(I32_BELOW);
        });
    }

    /// Adds so many places to `place`.
    pub fn further(&mut self, place: Local, places: usize) {
        self.get(place);
        self.size(places);
        self.write(I32_ADD);
        self.set(place);
    }

    /// A local for a whole number, which is 0 whenever the function comes here.
    pub fn zero(&mut self) -> Local {
        let local = self.local(Lane::Truth, Width::One);
        self.i32(0);
        self.set(local);
        local
    }

    /// `body` for each eight of so many places, with the first of the eight.
    pub fn over(&mut self, places: impl Into<Count>, body: impl FnOnce(&mut Self, Local)) {
        match places.into() {
            Count::Is(0) => {}
            Count::Is(places) => self.rounds(places, body),
            Count::In(places) => {
                self.get(places);
                self.when(|function| function.rounds(places, body));
            }
        }
    }

    /// One round at least, and another while there are places left.
    fn rounds(&mut self, places: impl Into<Count>, body: impl FnOnce(&mut Self, Local)) {
        let place = self.zero();
        self.until(place, places, |function| {
            body(function, place);
            function.further(place, EIGHT);
        });
    }

    fn encoded(&self) -> Vec<u8> {
        let mut body = vec![];
        let runs = self.locals.chunk_by(|one, next| one == next);
        list(&mut body, runs, |body, run| {
            unsigned(body, whole(run.len()));
            body.push(run[0]);
        });
        body.extend(&self.code);
        body.push(0x0b);
        body
    }
}

/// A module with a memory of so many bytes, exported as `memory`, that has the tables and that `begin` fills. It exports
/// each function by its name.
pub fn module(
    memory: usize,
    begin: Function,
    functions: Vec<(String, Function)>,
    tables: &BTreeMap<Vec<usize>, usize>,
) -> Vec<u8> {
    const PAGE: usize = 1 << 16;
    let mut module = b"\0asm\x01\0\0\0".to_vec();
    let mut section = |id: u8, content: &dyn Fn(&mut Vec<u8>)| {
        let mut bytes = vec![];
        content(&mut bytes);
        module.push(id);
        sized(&mut module, &bytes);
    };
    let begins = functions.len();
    let (names, mut functions): (Vec<_>, Vec<_>) = functions.into_iter().unzip();
    functions.push(begin);
    // Each function has a type of its own.
    section(1, &|bytes| {
        list(bytes, &functions, |bytes, function| {
            bytes.push(0x60);
            list(bytes, 0..function.parameters, |bytes, _| bytes.push(0x7f));
            bytes.push(0);
        });
    });
    section(3, &|bytes| {
        list(bytes, 0..functions.len(), |bytes, at| {
            unsigned(bytes, whole(at));
        });
    });
    section(5, &|bytes| {
        bytes.extend([1, 0]);
        unsigned(bytes, whole(memory.div_ceil(PAGE)));
    });
    section(7, &|bytes| {
        let functions = names.iter().map(|name| (name.as_str(), 0));
        let exports: Vec<_> = functions.enumerate().collect();
        let memory = (0, ("memory", 2));
        list(
            bytes,
            exports.into_iter().chain([memory]).collect::<Vec<_>>(),
            |bytes, (at, (name, sort))| {
                sized(bytes, name.as_bytes());
                bytes.push(sort);
                unsigned(bytes, whole(at));
            },
        );
    });
    section(8, &|bytes| unsigned(bytes, whole(begins)));
    section(10, &|bytes| {
        list(bytes, &functions, |bytes, function| {
            sized(bytes, &function.encoded());
        });
    });
    section(11, &|bytes| {
        list(bytes, tables, |bytes, (table, at)| {
            bytes.extend([0, 0x41]);
            signed(bytes, whole(*at).into());
            bytes.push(0x0b);
            let rows = table.iter().map(|value| whole(*value).to_le_bytes());
            sized(bytes, &rows.flatten().collect::<Vec<_>>());
        });
    });
    module
}

fn list<I: IntoIterator>(
    bytes: &mut Vec<u8>,
    items: I,
    mut write: impl FnMut(&mut Vec<u8>, I::Item),
) {
    let items: Vec<_> = items.into_iter().collect();
    unsigned(bytes, whole(items.len()));
    for item in items {
        write(bytes, item);
    }
}

fn sized(bytes: &mut Vec<u8>, content: &[u8]) {
    unsigned(bytes, whole(content.len()));
    bytes.extend(content);
}

/// LEB128: seven bits to a byte, the lowest first.
fn unsigned(bytes: &mut Vec<u8>, mut value: u32) {
    while value > 0x7f {
        bytes.push(byte(value & 0x7f) | 0x80);
        value >>= 7;
    }
    bytes.push(byte(value));
}

fn signed(bytes: &mut Vec<u8>, mut value: i64) {
    while !(-64..64).contains(&value) {
        bytes.push(byte(value & 0x7f) | 0x80);
        value >>= 7;
    }
    bytes.push(byte(value & 0x7f));
}

fn byte(value: impl TryInto<u8>) -> u8 {
    let value = value.try_into().ok();
    value.expect("it fits a byte")
}

/// A module has 32 bits for each size and address.
fn whole(value: usize) -> u32 {
    u32::try_from(value).expect("a module has less than four gigabytes")
}
