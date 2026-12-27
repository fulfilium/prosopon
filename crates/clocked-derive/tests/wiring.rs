//! What a machine says of its wiring is what it does: the delay that it describes from each input is the delay that is
//! measured, for the derive's forms and for the pieces of `clocked` that take an input, over parts of 0 to 8 ticks of
//! delay and parts that give nothing of what they hear. A struct whose parts hear each other steps as its equations
//! written by hand.

use std::num::NonZeroUsize;

use clocked::wiring::{Answers, Wire};
use clocked::{
    Clock, Delay, DelayLine, Keyed, Machine, Part, Pipe, Pool, Readout, Reset, Runner, Tick,
    Together, Wiring, laws,
};
use clocked_derive::Part;
use proptest::prelude::*;

struct Beat;
impl Clock for Beat {}

/// A part written by hand that says how late it answers.
#[derive(Clone)]
enum Lag {
    Now,
    Later(u64, DelayLine<f32>),
    /// Gives nothing of what it hears.
    Deaf,
}

impl Lag {
    /// `ticks` late, or deaf.
    fn new(ticks: Option<u64>) -> Self {
        let Some(ticks) = ticks else {
            return Self::Deaf;
        };
        let len = usize::try_from(ticks).expect("a short delay");
        NonZeroUsize::new(len).map_or(Self::Now, |len| {
            Self::Later(ticks, DelayLine::new(len, 0.0))
        })
    }
}

impl Machine for Lag {
    type Clock = Beat;
    type In<'t> = f32;
    type Out = f32;
    fn step(&mut self, _: Tick<Beat>, x: f32) -> f32 {
        match self {
            Self::Now => x,
            Self::Later(_, line) => line.feed(|old| (old, x)),
            Self::Deaf => 0.0,
        }
    }

    fn wiring(&self) -> Wiring {
        let delay = match self {
            Self::Now => Delay::After(0),
            Self::Later(ticks, _) => Delay::After(*ticks),
            Self::Deaf => Delay::Never,
        };
        Wiring::part::<Self>(Answers::All(delay))
    }
}

impl Reset for Lag {
    fn reset(&mut self) {
        if let Self::Later(_, line) = self {
            line.reset();
        }
    }
}

impl Readout for Lag {
    type Reading = ();
    fn reading(&self) {}
}

/// A [`Lag`] as a part of a routed product, of a sum and of a keyed list.
struct Held(Lag);

impl Machine for Held {
    type Clock = Beat;
    type In<'t> = (&'t (), f32);
    type Out = f32;
    fn step(&mut self, tick: Tick<Beat>, ((), x): Self::In<'_>) -> f32 {
        self.0.step(tick, x)
    }

    fn wiring(&self) -> Wiring {
        self.0.wiring()
    }
}

impl Reset for Held {
    fn reset(&mut self) {
        self.0.reset();
    }
}

impl Readout for Held {
    type Reading = ();
    fn reading(&self) {}
}

impl Part for Held {
    type Lent<'t> = &'t ();
    type Ev = f32;
}

/// The sum of two values, late.
struct Sum(Lag);

impl Machine for Sum {
    type Clock = Beat;
    type In<'t> = (f32, f32);
    type Out = f32;
    fn step(&mut self, tick: Tick<Beat>, (a, b): (f32, f32)) -> f32 {
        self.0.step(tick, a + b)
    }

    fn wiring(&self) -> Wiring {
        self.0.wiring()
    }
}

/// One, on every tick.
struct One;

impl Machine for One {
    type Clock = Beat;
    type In<'t> = ();
    type Out = f32;
    fn step(&mut self, _: Tick<Beat>, (): ()) -> f32 {
        1.0
    }
}

#[derive(Part)]
#[part(clock = Beat, every_tick, input(x: f32, y: f32), out = |sum, late, one| -> [f32; 3] { [sum, late, one] })]
struct Mesh {
    #[part(from(x))]
    a: Lag,
    #[part(from(y))]
    b: Lag,
    #[part(from(|a, b| a + b))]
    sum: Lag,
    #[part(from(sum, |a, y| a + y))]
    late: Sum,
    #[part(from())]
    one: One,
}

impl Mesh {
    fn new([a, b, sum, late]: [Option<u64>; 4]) -> Self {
        Self {
            a: Lag::new(a),
            b: Lag::new(b),
            sum: Lag::new(sum),
            late: Sum(Lag::new(late)),
            one: One,
        }
    }
}

/// How many values come in one tick, and their sum.
struct Heard;

impl Machine for Heard {
    type Clock = Beat;
    type In<'t> = &'t [f32];
    type Out = f32;
    fn step(&mut self, _: Tick<Beat>, values: &[f32]) -> f32 {
        values.iter().sum()
    }
}

/// A part that listens and gives nothing, which nobody has to hear.
struct Listens;

impl Machine for Listens {
    type Clock = Beat;
    type In<'t> = f32;
    type Out = ();
    fn step(&mut self, _: Tick<Beat>, _: f32) {}
}

/// One borrowed input, and a struct whose parts hear each other as a part.
#[derive(Part)]
#[part(clock = Beat, every_tick, input(values: &'tick [f32]), out = |mesh| -> [f32; 3] { mesh })]
struct Outer {
    #[part(from(values))]
    heard: Heard,
    #[part(from(heard, |heard| heard))]
    mesh: Mesh,
    #[part(from(|mesh| mesh[0]))]
    listens: Listens,
}

#[derive(Part)]
#[part(clock = Beat, every_tick, derive(Clone, PartialEq))]
struct Beside {
    a: Lag,
    b: Lag,
}

#[derive(Part)]
#[part(clock = Beat, lent = (), derive(Clone, PartialEq))]
struct Routed {
    #[part(lent = |l: &()| l)]
    a: Held,
    #[part(lent = |l: &()| l)]
    b: Held,
}

#[derive(Part)]
#[part(clock = Beat, lent = (), derive(Clone, PartialEq))]
enum Either {
    #[part(lent = |l: &()| l)]
    A(Held),
    #[part(lent = |l: &()| l)]
    B(Held),
}

fn lags() -> impl Strategy<Value = Option<u64>> {
    prop::option::weighted(0.85, 0..9_u64)
}

/// Inputs no two of which next to each other are alike, and a tick to change one at.
fn signal() -> impl Strategy<Value = (Vec<f32>, usize)> {
    let values = [0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0_f32];
    (0..20_usize).prop_map(move |at| (values.into_iter().cycle().take(at + 30).collect(), at))
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2000))]

    #[test]
    fn a_struct_whose_parts_hear_each_other_steps_as_its_equations(
        lag in [lags(), lags(), lags(), lags()],
        input in prop::collection::vec((0..100_u8, 0..100_u8), 0..40),
    ) {
        let mut mesh = Mesh::new(lag);
        let [mut a, mut b, mut sum, mut late] = lag.map(Lag::new);
        let mut run = Runner::new(Beat);
        let mut beside = Runner::new(Beat);
        for (x, y) in input {
            let (x, y) = (f32::from(x), f32::from(y));
            let got = run.step(&mut mesh, (x, y));
            let tick = beside.tick();
            let a = a.step(tick, x);
            let b = b.step(tick, y);
            let sum = sum.step(tick, a + b);
            let late = late.step(tick, sum + (a + y));
            let wanted = [sum, late, 1.0];
            prop_assert_eq!(got.map(f32::to_bits), wanted.map(f32::to_bits));
        }
    }

    #[test]
    fn the_delay_of_parts_that_hear_each_other_is_as_described(
        lag in [lags(), lags(), lags(), lags()],
        (input, at) in signal(),
        from in 0..2_usize,
    ) {
        let pairs: Vec<(f32, f32)> = input.iter().map(|&x| (x, x)).collect();
        let (x, y) = pairs[at];
        let changed = if from == 0 { (100.0, y) } else { (x, 100.0) };
        let make = || Mesh::new(lag);
        laws::delay_is_as_described(make, &pairs, at, Wire::InputAt(from), changed);

        let slices: Vec<&[f32]> = input.iter().map(std::slice::from_ref).collect();
        let outer = || Outer {
            heard: Heard,
            mesh: Mesh::new(lag),
            listens: Listens,
        };
        laws::delay_is_as_described(outer, &slices, at, Wire::Input, &[100.0]);
    }

    #[test]
    fn the_delay_of_pipes_arrays_pools_and_columns_is_as_described(
        [a, b, c] in [lags(), lags(), lags()],
        (input, at) in signal(),
        from in 0..2_usize,
    ) {
        let pipes = || Pipe(Pipe(Lag::new(a), Lag::new(b)), Lag::new(c));
        laws::delay_is_as_described(pipes, &input, at, Wire::Input, 100.0);

        let lag = [Lag::new(a), Lag::new(b)];
        let pairs: Vec<[f32; 2]> = input.iter().map(|&x| [x, x]).collect();
        let mut changed = pairs[at];
        changed[from] = 100.0;
        let array = || lag.clone().map(|lag| Pipe(Lag::Now, lag));
        laws::delay_is_as_described(array, &pairs, at, Wire::InputAt(from), changed);

        // The second slot is free, so it gives nothing of what it is told.
        let pool = || {
            let mut slots = lag.clone().into_iter();
            let mut pool = Pool::<Lag, 2>::new(|| slots.next().expect("two slots"));
            pool.spawn().expect("a free slot");
            pool
        };
        laws::delay_is_as_described(pool, &pairs, at, Wire::InputAt(from), changed);

        let columns = || Together(Vec::leak(lag.to_vec()));
        laws::delay_is_as_described(columns, &input, at, Wire::Input, 100.0);
    }
}

#[test]
fn the_delay_of_the_derives_other_forms_and_of_a_keyed_list_is_as_described() {
    let lag = || Lag::new(Some(3));

    // A delay that ends past the input has nothing to be heard in.
    laws::delay_is_as_described(lag, &[1.0; 4], 2, Wire::Input, 2.0);

    let beside = || Beside { a: lag(), b: lag() };
    let pairs: Vec<BesideIn> = vec![BesideFields { a: 1.0, b: 1.0 }; 8];
    let changed = BesideFields { a: 1.0, b: 2.0 };
    laws::delay_is_as_described(beside, &pairs, 2, Wire::InputAt(1), changed);

    // An event for another part is another answer at once, which no part's delay holds back.
    let routed = || Routed {
        a: Held(lag()),
        b: Held(lag()),
    };
    let events = vec![(&(), RoutedField::<f32, f32>::A(1.0)); 8];
    laws::delay_is_as_described(routed, &events, 2, Wire::Input, (&(), RoutedField::B(1.0)));

    let events = vec![(&(), EitherVariant::<f32, f32>::A(1.0)); 8];
    for kind in [Either::A as fn(Held) -> Either, Either::B] {
        let changed = (&(), EitherVariant::B(1.0));
        laws::delay_is_as_described(|| kind(Held(lag())), &events, 2, Wire::Input, changed);
    }

    let keyed = || {
        let mut keyed = Keyed::<u8, Held, (), 2>::new(|| Held(lag()), |(), _| Some(&()));
        keyed.reconcile([1, 2]).expect("two slots");
        keyed
    };
    let events = [(&(), (1, 1.0)); 8];
    laws::delay_is_as_described(keyed, &events, 2, Wire::Input, (&(), (2, 1.0)));
}
