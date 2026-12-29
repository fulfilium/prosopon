//! Random circuits on two clocks, written with the signals that everybody has. A tape of numbers makes each choice, so a
//! shorter tape with smaller numbers is a smaller circuit.

use clocked::Clock;

use super::bits::Bits;
use crate::circuit::{Circuit, On, Values};
use crate::layer::{Id, Kind, Numeric};
use crate::signal::{Sheet, Signal, choose, latest};

/// More than the eight lanes of a sum.
pub const PLACES: usize = 11;

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Sound;
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Frame;
impl Clock for Sound {}
impl Clock for Frame {}

/// What goes in at each tick, and what comes out: one of each kind and size, and a second `f32`, so that two of them differ in
/// nothing but which one they are.
pub type Port = (
    f32,
    f64,
    bool,
    [f32; PLACES],
    [f64; PLACES],
    [bool; PLACES],
    f32,
);
type Ports<'p, C> = <Port as Values>::Signals<'p, C>;
type Names = <Port as Values>::Names;

/// The layers of `ports`, each with the bits of its value in `values`.
pub fn values(ports: &<Port as Values>::Ports, values: Port) -> Vec<(Id, Vec<u64>)> {
    fn bank<K: Bits>(bank: [K; PLACES]) -> Vec<u64> {
        bank.map(K::bits).to_vec()
    }
    let mut layers = vec![];
    Port::named(ports, &SOUND, &mut layers);
    let (a, b, c, more, wides, truths, second) = values;
    let bits = [
        vec![a.bits()],
        vec![b.bits()],
        vec![c.bits()],
        bank(more),
        bank(wides),
        bank(truths),
        vec![second.bits()],
    ];
    layers.into_iter().map(|(id, _)| id).zip(bits).collect()
}

pub type One = On<Sound, Port, Port>;
pub type Two = (On<Sound, Port, Port>, On<Frame, Port, Port>);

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

    pub fn value<K: Drawn>(&mut self) -> K {
        match self.below(4) {
            0 => K::EDGES[self.below(K::EDGES.len())],
            _ => K::plain(self.below(33)),
        }
    }

    pub fn port(&mut self) -> Port {
        fn bank<K: Drawn>(tape: &mut Tape<'_>) -> [K; PLACES] {
            std::array::from_fn(|_| tape.value())
        }
        let one = (self.value(), self.value(), self.value());
        let banks = (bank(self), bank(self), bank(self));
        (one.0, one.1, one.2, banks.0, banks.1, banks.2, self.value())
    }
}

/// A kind that the tape can choose a value or a signal of.
pub trait Drawn: Kind + Bits {
    /// The values at which an operation is most likely to be wrong.
    const EDGES: &'static [Self];
    /// One of 33 others.
    fn plain(choice: usize) -> Self;
    fn shelf<'a, 'p, C, const N: usize>(
        shelves: &'a mut Shelves<'p, C, N>,
    ) -> &'a mut Vec<Signal<'p, C, Self, N>>;
    /// A truth that needs `x`.
    fn test<'p, C: Clock, const N: usize>(
        x: Signal<'p, C, Self, N>,
        y: Signal<'p, C, Self, N>,
    ) -> Signal<'p, C, bool, N>;
}

macro_rules! drawn {
    ($kind:ident, $shelf:ident, $edges:expr, $plain:expr, $test:expr) => {
        impl Drawn for $kind {
            const EDGES: &'static [Self] = $edges;

            fn plain(choice: usize) -> Self {
                $plain(choice)
            }

            fn shelf<'a, 'p, C, const N: usize>(
                shelves: &'a mut Shelves<'p, C, N>,
            ) -> &'a mut Vec<Signal<'p, C, Self, N>> {
                &mut shelves.$shelf
            }

            fn test<'p, C: Clock, const N: usize>(
                x: Signal<'p, C, Self, N>,
                y: Signal<'p, C, Self, N>,
            ) -> Signal<'p, C, bool, N> {
                $test(x, y)
            }
        }
    };
}
drawn!(
    f32,
    narrow,
    &[
        0.0,
        -0.0,
        0.1,
        16_777_216.0,
        1.0e-45,
        f32::MAX,
        f32::INFINITY,
        f32::NAN
    ],
    |choice| f32::from(i16::try_from(choice).expect("one of 33") - 16) / 8.0,
    |x: Signal<'p, C, Self, N>, y| x.below(y)
);
drawn!(
    f64,
    wide,
    &[
        0.0,
        -0.0,
        0.1,
        1100.0,
        -1074.0,
        5.0e-324,
        f64::MAX,
        f64::INFINITY,
        f64::NAN
    ],
    |choice| f64::from(i16::try_from(choice).expect("one of 33") - 16) / 8.0,
    |x: Signal<'p, C, Self, N>, y| x.below(y)
);
drawn!(
    bool,
    truth,
    &[false, true],
    |choice| choice % 2 == 1,
    |x, _| x
);

/// The signals of one clock and one size that are written so far.
pub struct Shelves<'p, C, const N: usize> {
    narrow: Vec<Signal<'p, C, f32, N>>,
    wide: Vec<Signal<'p, C, f64, N>>,
    truth: Vec<Signal<'p, C, bool, N>>,
}

pub struct Pool<'p, C> {
    one: Shelves<'p, C, 1>,
    many: Shelves<'p, C, PLACES>,
}

pub struct Pools<'p> {
    sound: Pool<'p, Sound>,
    frame: Pool<'p, Frame>,
}

trait Side: Clock {
    fn pool<'a, 'p>(pools: &'a mut Pools<'p>) -> &'a mut Pool<'p, Self>
    where
        Self: Sized;
}

impl Side for Sound {
    fn pool<'a, 'p>(pools: &'a mut Pools<'p>) -> &'a mut Pool<'p, Sound> {
        &mut pools.sound
    }
}

impl Side for Frame {
    fn pool<'a, 'p>(pools: &'a mut Pools<'p>) -> &'a mut Pool<'p, Frame> {
        &mut pools.frame
    }
}

impl<'p, C: Clock> Pool<'p, C> {
    /// With an input of each kind and size, or with nothing for a clock that the circuit does not have.
    fn new(inputs: Option<Ports<'p, C>>) -> Self {
        let mut pool = Pool {
            one: Shelves::new(),
            many: Shelves::new(),
        };
        if let Some((narrow, wide, truth, narrows, wides, truths, second)) = inputs {
            (pool.one.narrow, pool.many.narrow) = (vec![narrow, second], vec![narrows]);
            (pool.one.wide, pool.many.wide) = (vec![wide], vec![wides]);
            (pool.one.truth, pool.many.truth) = (vec![truth], vec![truths]);
        }
        pool
    }

    fn outputs(&mut self, sheet: Sheet<'p>, tape: &mut Tape<'_>) -> Ports<'p, C> {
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

impl<'p, C: Clock, const N: usize> Shelves<'p, C, N> {
    fn new() -> Self {
        Shelves {
            narrow: vec![],
            wide: vec![],
            truth: vec![],
        }
    }

    /// Often one of the last, so that what was just written goes on; now and then a constant.
    fn pick<K: Drawn>(&mut self, sheet: Sheet<'p>, tape: &mut Tape<'_>) -> Signal<'p, C, K, N> {
        let grown = K::shelf(self);
        let last = grown.len();
        match tape.below(8) {
            0 => sheet.always(tape.value()),
            1 | 2 => grown[tape.below(last)],
            _ => grown[last - 1 - tape.below(last.min(2))],
        }
    }

    fn put<K: Drawn>(&mut self, signal: Signal<'p, C, K, N>) {
        K::shelf(self).push(signal);
    }

    fn number<K: Drawn + Numeric>(&mut self, sheet: Sheet<'p>, tape: &mut Tape<'_>) {
        let (x, y) = (self.pick::<K>(sheet, tape), self.pick::<K>(sheet, tape));
        match tape.below(8) {
            0 => self.put(x + y),
            1 => self.put(x - y),
            2 => self.put(x * y),
            3 => self.put(x / y),
            4 => self.put(x.sqrt()),
            5 => self.put(x.below(y)),
            6 => self.put(x.above(y)),
            _ => self.choice::<K>(sheet, tape),
        }
    }

    fn choice<K: Drawn>(&mut self, sheet: Sheet<'p>, tape: &mut Tape<'_>) {
        let when = self.pick(sheet, tape);
        let (then, otherwise) = (self.pick::<K>(sheet, tape), self.pick::<K>(sheet, tape));
        self.put(choose(when, then, otherwise));
    }

    /// A signal of the kind `K` that needs `cut` for most tapes, so that the loop comes back to itself.
    fn needs<K: Drawn, L: Drawn>(
        &mut self,
        cut: Signal<'p, C, L, N>,
        sheet: Sheet<'p>,
        tape: &mut Tape<'_>,
    ) -> Signal<'p, C, K, N> {
        let (x, y) = (self.pick(sheet, tape), self.pick(sheet, tape));
        match tape.below(4) {
            0 => x,
            _ => choose(L::test(cut, self.pick(sheet, tape)), x, y),
        }
    }

    fn operation(&mut self, sheet: Sheet<'p>, tape: &mut Tape<'_>) {
        let x: Signal<'p, C, f64, N> = self.pick(sheet, tape);
        match tape.below(10) {
            0..=2 => self.number::<f32>(sheet, tape),
            3 | 4 => self.number::<f64>(sheet, tape),
            5 => self.choice::<bool>(sheet, tape),
            6 => self.put(x.narrow()),
            7 => {
                let narrow = self.pick::<f32>(sheet, tape);
                self.put(narrow.wide());
            }
            8 => self.put(if tape.below(2) == 0 {
                x.floor()
            } else {
                x.exponent()
            }),
            _ => {
                let n = self.pick::<f64>(sheet, tape);
                self.put(x.scale(n));
            }
        }
    }
}

/// How a circuit grows: on one clock, or on two.
struct Growth<'t, 'a> {
    tape: &'t mut Tape<'a>,
    clocks: usize,
    /// How many steps it may still take, inside its loops too.
    left: usize,
}

impl<'t, 'c> Growth<'t, 'c> {
    fn new(tape: &'t mut Tape<'c>, clocks: usize) -> Self {
        let left = tape.below(32);
        Growth { tape, clocks, left }
    }

    fn steps<'p>(&mut self, most: usize, sheet: Sheet<'p>, pools: &mut Pools<'p>) {
        for _ in 0..most {
            if let Some(left) = self.left.checked_sub(1) {
                self.left = left;
                self.step(sheet, pools);
            }
        }
    }

    fn step<'p>(&mut self, sheet: Sheet<'p>, pools: &mut Pools<'p>) {
        match (self.tape.below(self.clocks), self.tape.below(self.clocks)) {
            (0, 0) => self.on::<Sound, Sound>(sheet, pools),
            (0, _) => self.on::<Sound, Frame>(sheet, pools),
            (_, 0) => self.on::<Frame, Sound>(sheet, pools),
            _ => self.on::<Frame, Frame>(sheet, pools),
        }
    }

    /// Something more on the clock `C`. What it takes from an earlier tick comes from `F`, so it is a delay when they are
    /// the same.
    fn on<'p, C: Side, F: Side>(&mut self, sheet: Sheet<'p>, pools: &mut Pools<'p>) {
        fn one<'a, 'p, C>(pool: &'a mut Pool<'p, C>) -> &'a mut Shelves<'p, C, 1> {
            &mut pool.one
        }
        fn many<'a, 'p, C>(pool: &'a mut Pool<'p, C>) -> &'a mut Shelves<'p, C, PLACES> {
            &mut pool.many
        }
        match self.tape.below(12) {
            0..=3 => C::pool(pools).one.operation(sheet, self.tape),
            4 | 5 => C::pool(pools).many.operation(sheet, self.tape),
            6 => {
                let Pool { one, many } = C::pool(pools);
                match self.tape.below(5) {
                    0 => many.put(one.pick::<f32>(sheet, self.tape).each()),
                    1 => many.put(one.pick::<f64>(sheet, self.tape).each()),
                    2 => many.put(one.pick::<bool>(sheet, self.tape).each()),
                    3 => one.put(many.pick::<f32>(sheet, self.tape).sum()),
                    _ => one.put(many.pick::<f64>(sheet, self.tape).sum()),
                }
            }
            7 => match self.tape.below(5) {
                0 => self.earlier::<C, F, f32, 1>(sheet, pools, one, one),
                1 => self.earlier::<C, F, f64, 1>(sheet, pools, one, one),
                2 => self.earlier::<C, F, bool, 1>(sheet, pools, one, one),
                3 => self.earlier::<C, F, f32, PLACES>(sheet, pools, many, many),
                _ => self.earlier::<C, F, bool, PLACES>(sheet, pools, many, many),
            },
            _ => match self.tape.below(4) {
                0 => self.feedback::<C, F, f32, f32, 1>(sheet, pools, one, one),
                1 => self.feedback::<C, F, f64, bool, 1>(sheet, pools, one, one),
                2 => self.feedback::<C, F, bool, f32, 1>(sheet, pools, one, one),
                _ => self.feedback::<C, F, f32, f64, PLACES>(sheet, pools, many, many),
            },
        }
    }

    fn earlier<'p, C: Side, F: Side, K: Drawn, const N: usize>(
        &mut self,
        sheet: Sheet<'p>,
        pools: &mut Pools<'p>,
        to: for<'a> fn(&'a mut Pool<'p, C>) -> &'a mut Shelves<'p, C, N>,
        from: for<'a> fn(&'a mut Pool<'p, F>) -> &'a mut Shelves<'p, F, N>,
    ) {
        let now = from(F::pool(pools)).pick::<K>(sheet, self.tape);
        to(C::pool(pools)).put(latest(self.tape.value()).of(now));
    }

    /// Two signals that need each other, with more of the circuit inside the loop.
    fn feedback<'p, C: Side, F: Side, K: Drawn, L: Drawn, const N: usize>(
        &mut self,
        sheet: Sheet<'p>,
        pools: &mut Pools<'p>,
        to: for<'a> fn(&'a mut Pool<'p, C>) -> &'a mut Shelves<'p, C, N>,
        from: for<'a> fn(&'a mut Pool<'p, F>) -> &'a mut Shelves<'p, F, N>,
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

pub fn one(tape: &mut Tape<'_>) -> Circuit<One> {
    Circuit::new("one", (SOUND, HEARD), |sheet, inputs| {
        let mut pools = Pools {
            sound: Pool::new(Some(inputs)),
            frame: Pool::new(None),
        };
        let mut growth = Growth::new(tape, 1);
        growth.steps(growth.left, sheet, &mut pools);
        pools.sound.outputs(sheet, tape)
    })
}

pub fn two(tape: &mut Tape<'_>) -> Circuit<Two> {
    Circuit::new(
        "two",
        ((SOUND, HEARD), (FRAME, DRAWN)),
        |sheet, (sound, frame)| {
            let mut pools = Pools {
                sound: Pool::new(Some(sound)),
                frame: Pool::new(Some(frame)),
            };
            let mut growth = Growth::new(tape, 2);
            growth.steps(growth.left, sheet, &mut pools);
            (
                pools.sound.outputs(sheet, tape),
                pools.frame.outputs(sheet, tape),
            )
        },
    )
}
