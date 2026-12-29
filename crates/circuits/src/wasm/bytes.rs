//! The bytes of a WebAssembly module: the instructions that the compiler uses, and the sections of a module with a memory
//! and some functions. The numbers are those of the WebAssembly specification, "Binary Format".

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

const fn both(one: u8, lanes: u8) -> Both {
    Both {
        one: Instruction::Plain(one),
        lanes: Instruction::Vector(lanes),
    }
}

pub const SELECT: Both = both(0x1b, 0x52);

/// The instructions on both widths of number.
pub struct Numeric {
    pub add: Both,
    pub subtract: Both,
    pub multiply: Both,
    pub divide: Both,
    pub root: Both,
    pub below: Both,
    pub above: Both,
}

pub const F32: Numeric = Numeric {
    add: both(0x92, 0xe4),
    subtract: both(0x93, 0xe5),
    multiply: both(0x94, 0xe6),
    divide: both(0x95, 0xe7),
    root: both(0x91, 0xe3),
    below: both(0x5d, 0x43),
    above: both(0x5e, 0x44),
};
pub const F64: Numeric = Numeric {
    add: both(0xa0, 0xf0),
    subtract: both(0xa1, 0xf1),
    multiply: both(0xa2, 0xf2),
    divide: both(0xa3, 0xf3),
    root: both(0x9f, 0xef),
    below: both(0x63, 0x49),
    above: both(0x64, 0x4a),
};
pub const F64_ABSOLUTE: Both = both(0x99, 0xec);
pub const F64_FLOOR: Both = both(0x9c, 0x75);
pub const F64_LEAST: Both = both(0xa4, 0xf4);
pub const F64_MOST: Both = both(0xa5, 0xf5);
pub const F64_DIFFERS: Both = both(0x62, 0x48);
pub const F64_AT_MOST: Both = both(0x65, 0x4b);

pub const I32_IS_ZERO: Instruction = Instruction::Plain(0x45);
pub const I32_ADD: Instruction = Instruction::Plain(0x6a);
pub const I64_AND: Instruction = Instruction::Plain(0x83);
pub const I64_ADD: Instruction = Instruction::Plain(0x7c);
pub const I64_LEFT: Instruction = Instruction::Plain(0x86);
pub const I64_RIGHT: Instruction = Instruction::Plain(0x88);
pub const F32_OF_F64: Instruction = Instruction::Plain(0xb6);
pub const F64_OF_F32: Instruction = Instruction::Plain(0xbb);
pub const F64_OF_I64: Instruction = Instruction::Plain(0xb9);
pub const I64_OF_F64: Instruction = Instruction::Saturating(6);
pub const BITS_OF_F64: Instruction = Instruction::Plain(0xbd);
pub const F64_OF_BITS: Instruction = Instruction::Plain(0xbf);

pub const V128_AND: Instruction = Instruction::Vector(0x4e);
pub const F32X4_OF_F64X2: Instruction = Instruction::Vector(0x5e);
pub const F64X2_OF_F32X4: Instruction = Instruction::Vector(0x5f);
pub const I32X4_NEGATE: Instruction = Instruction::Vector(0xa1);
pub const I64X2_ALL: Instruction = Instruction::Vector(0xc3);
pub const I64X2_OF_I32X4: Instruction = Instruction::Vector(0xc7);
pub const I64X2_LEFT: Instruction = Instruction::Vector(0xcb);
pub const I64X2_RIGHT: Instruction = Instruction::Vector(0xcd);
pub const I64X2_ADD: Instruction = Instruction::Vector(0xce);
pub const I32X4_OF_F64X2: Instruction = Instruction::Vector(0xfc);
pub const F64X2_OF_I32X4: Instruction = Instruction::Vector(0xfe);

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

/// How many whole numbers of 32 bits each function takes. They are its first locals.
const PARAMETERS: u8 = 3;

/// The body of a function while it is written.
pub struct Function {
    code: Vec<u8>,
    locals: Vec<u8>,
}

impl Function {
    pub fn new() -> (Self, [Local; PARAMETERS as usize]) {
        let function = Function {
            code: vec![],
            locals: vec![],
        };
        (function, [0, 1, 2].map(Local))
    }

    pub fn local(&mut self, lane: Lane, width: Width) -> Local {
        self.locals.push(match width {
            Width::One => lane.of_value(),
            Width::Lanes => 0x7b,
        });
        Local(u32::from(PARAMETERS) + whole(self.locals.len() - 1))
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

    /// The value of one lane of the vector before it, which holds numbers.
    pub fn extract(&mut self, lane: Lane, at: usize) {
        self.write(Instruction::Vector(match lane {
            Lane::Truth => 0x1b,
            Lane::F32 => 0x1f,
            Lane::F64 => 0x21,
        }));
        self.code.push(byte(at));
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

    pub fn close(&mut self) {
        self.code.push(0x0b);
    }

    /// `body`, as many times as the number in `times` says, which is then 0.
    pub fn repeat(&mut self, times: Local, body: impl FnOnce(&mut Self)) {
        self.get(times);
        self.when(|function| {
            function.code.extend([0x03, 0x40]);
            body(function);
            function.get(times);
            function.i32(-1);
            function.write(I32_ADD);
            function.tee(times);
            function.code.extend([0x0d, 0]);
            function.close();
        });
    }

    fn encoded(self) -> Vec<u8> {
        let mut body = vec![];
        let runs = self.locals.chunk_by(|one, next| one == next);
        list(&mut body, runs, |body, run| {
            unsigned(body, whole(run.len()));
            body.push(run[0]);
        });
        body.extend(self.code);
        body.push(0x0b);
        body
    }
}

/// A module with a memory, exported as `memory`, that begins with `begins`. It exports each function by its name.
pub fn module(begins: &[u8], functions: Vec<(String, Function)>) -> Vec<u8> {
    const PAGE: usize = 1 << 16;
    let mut module = b"\0asm\x01\0\0\0".to_vec();
    let mut section = |id: u8, content: &dyn Fn(&mut Vec<u8>)| {
        let mut bytes = vec![];
        content(&mut bytes);
        module.push(id);
        sized(&mut module, &bytes);
    };
    let (names, functions): (Vec<_>, Vec<_>) = functions.into_iter().unzip();
    let bodies: Vec<_> = functions.into_iter().map(Function::encoded).collect();
    section(1, &|bytes| {
        bytes.extend([1, 0x60]);
        list(bytes, 0..PARAMETERS, |bytes, _| bytes.push(0x7f));
        bytes.push(0);
    });
    section(3, &|bytes| list(bytes, &names, |bytes, _| bytes.push(0)));
    section(5, &|bytes| {
        bytes.extend([1, 0]);
        unsigned(bytes, whole(begins.len().div_ceil(PAGE)));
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
    section(10, &|bytes| {
        list(bytes, &bodies, |bytes, body| sized(bytes, body));
    });
    section(11, &|bytes| {
        // One piece, which goes to the address 0.
        bytes.extend([1, 0, 0x41, 0, 0x0b]);
        sized(bytes, begins);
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
