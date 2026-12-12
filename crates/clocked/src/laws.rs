//! The laws a machine keeps, as functions a test calls with its own machines and inputs. Rust cannot state an
//! equation in a trait bound, so a machine shows it is one by passing these. Each panics when its law fails.
//!
//! The laws that count allocations need [`Counting`] installed as the test's global allocator:
//!
//! ```ignore
//! #[global_allocator]
//! static COUNTING: clocked::laws::Counting = clocked::laws::Counting;
//! ```

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::convert::identity;
use std::fmt::Debug;
use std::hint::black_box;
use std::marker::PhantomData;

use crate::{Clock, Fixed, Machine, Mint, Periodic, Pipe, Prev, Readout, Reset, Tick};

/// The system allocator, counting the allocations and reallocations made on each thread.
pub struct Counting;

thread_local! {
    static TAKEN: Cell<usize> = const { Cell::new(0) };
}

// SAFETY: every call is passed to the system allocator unchanged.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        TAKEN.with(|n| n.set(n.get() + 1));
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        TAKEN.with(|n| n.set(n.get() + 1));
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

/// How many allocations `f` makes on this thread. Panics unless [`Counting`] is the global allocator, since then
/// every count would be 0.
pub fn allocations<T>(f: impl FnOnce() -> T) -> (T, usize) {
    let before = TAKEN.with(Cell::get);
    drop(black_box(Box::new(0u8)));
    let probe = TAKEN.with(Cell::get) - before;
    assert_eq!(probe, 1, "install laws::Counting as the global allocator");
    let before = TAKEN.with(Cell::get);
    let out = f();
    (out, TAKEN.with(Cell::get) - before)
}

/// One side of [`agree`]: a machine, how the common input becomes its input, and how its output and what is observed
/// of it become the common ones.
pub struct Shape<M, I, O, V> {
    pub machine: M,
    pub input: I,
    pub output: O,
    pub observe: V,
}

/// Two machines are one machine up to reshaping: stepped from tick 0 on one input each tick, put in each one's shape,
/// their outputs agree at every tick, and so do their observations after it.
pub fn agree<'a, L, R, X, O, V>(
    left: Shape<L, impl Fn(X) -> L::In<'a>, impl Fn(L::Out) -> O, impl Fn(&L) -> V>,
    right: Shape<R, impl Fn(X) -> R::In<'a>, impl Fn(R::Out) -> O, impl Fn(&R) -> V>,
    input: &[X],
) where
    L: Machine,
    R: Machine<Clock = L::Clock>,
    X: Clone,
    O: PartialEq + Debug,
    V: PartialEq + Debug,
{
    let (mut l, mut r) = (left.machine, right.machine);
    let (mut lm, mut rm) = (Mint::new(), Mint::new());
    for (n, x) in input.iter().enumerate() {
        assert_eq!(
            (left.output)(lm.step(&mut l, (left.input)(x.clone()))),
            (right.output)(rm.step(&mut r, (right.input)(x.clone()))),
            "output at tick {n}"
        );
        assert_eq!(
            (left.observe)(&l),
            (right.observe)(&r),
            "observed at tick {n}"
        );
    }
}

/// A machine taken as it is, with nothing observed.
type Plain<'a, M> = Shape<
    M,
    fn(<M as Machine>::In<'a>) -> <M as Machine>::In<'a>,
    fn(<M as Machine>::Out) -> <M as Machine>::Out,
    fn(&M),
>;

fn plain<'a, M: Machine>(machine: M) -> Plain<'a, M> {
    Shape {
        machine,
        input: identity,
        output: identity,
        observe: |_| (),
    }
}

/// `(a ▷ b) ▷ c = a ▷ (b ▷ c)`.
pub fn pipe_associates<'a, A, B, C>(
    a: impl Fn() -> A,
    b: impl Fn() -> B,
    c: impl Fn() -> C,
    input: &[A::In<'a>],
) where
    A: Machine,
    A::In<'a>: Copy,
    B: for<'t> Machine<Clock = A::Clock, In<'t> = A::Out>,
    C: for<'t> Machine<Clock = A::Clock, In<'t> = B::Out>,
    C::Out: PartialEq + Debug,
{
    agree(
        plain(Pipe(Pipe(a(), b()), c())),
        plain(Pipe(a(), Pipe(b(), c()))),
        input,
    );
}

/// `(a ⊗ b) ⊗ c ≅ a ⊗ (b ⊗ c)`, up to the reshaping of pairs on input and output.
pub fn product_associates<'a, A, B, C>(
    a: impl Fn() -> A,
    b: impl Fn() -> B,
    c: impl Fn() -> C,
    input: &[(A::In<'a>, B::In<'a>, C::In<'a>)],
) where
    A: Machine,
    B: Machine<Clock = A::Clock>,
    C: Machine<Clock = A::Clock>,
    (A::In<'a>, B::In<'a>, C::In<'a>): Copy,
    (A::Out, B::Out, C::Out): PartialEq + Debug,
{
    agree(
        Shape {
            machine: ((a(), b()), c()),
            input: |(x, y, z)| ((x, y), z),
            output: |((x, y), z)| (x, y, z),
            observe: |_: &_| (),
        },
        Shape {
            machine: (a(), (b(), c())),
            input: |(x, y, z)| (x, (y, z)),
            output: |(x, (y, z))| (x, y, z),
            observe: |_: &_| (),
        },
        input,
    );
}

/// The machine on `()`: no state, nothing in or out.
struct Unit<C>(PhantomData<fn() -> C>);

impl<C: Clock> Machine for Unit<C> {
    type Clock = C;
    type In<'t> = ();
    type Out = ();
    fn step(&mut self, _: Tick<C>, (): ()) {}
}

/// `a ⊗ unit ≅ a`.
pub fn product_has_unit<'a, A>(a: impl Fn() -> A, input: &[A::In<'a>])
where
    A: Machine,
    A::In<'a>: Copy,
    A::Out: PartialEq + Debug,
{
    agree(
        Shape {
            machine: (a(), Unit(PhantomData)),
            input: |x| (x, ()),
            output: |(x, ())| x,
            observe: |_: &_| (),
        },
        plain(a()),
        input,
    );
}

/// `(a ▷ b) ⊗ (c ▷ d) = (a ⊗ c) ▷ (b ⊗ d)`.
pub fn pipe_interchanges_with_product<'a, A, B, C, D>(
    a: impl Fn() -> A,
    b: impl Fn() -> B,
    c: impl Fn() -> C,
    d: impl Fn() -> D,
    input: &[(A::In<'a>, C::In<'a>)],
) where
    A: Machine,
    B: for<'t> Machine<Clock = A::Clock, In<'t> = A::Out>,
    C: Machine<Clock = A::Clock>,
    D: for<'t> Machine<Clock = A::Clock, In<'t> = C::Out>,
    (A::In<'a>, C::In<'a>): Copy,
    (B::Out, D::Out): PartialEq + Debug,
{
    agree(
        plain((Pipe(a(), b()), Pipe(c(), d()))),
        plain(Pipe((a(), c()), (b(), d()))),
        input,
    );
}

/// Feedback slides a delay across a stateless map `f` on its wire: feeding `zₙ₋₁` through `f` into the step
/// answers as feeding `f(zₙ)` back, started at `f(z₋₁)`.
pub fn delay_slides<X: Copy, Z: Copy, O: PartialEq + Debug>(
    step: impl Fn(X, Z) -> (O, Z),
    f: impl Fn(Z) -> Z,
    first: Z,
    input: &[X],
) {
    let (mut before, mut after) = (Prev::new(first), Prev::new(f(first)));
    for (n, &x) in input.iter().enumerate() {
        assert_eq!(
            before.feed(|z| step(x, f(z))),
            after.feed(|w| {
                let (out, z) = step(x, w);
                (out, f(z))
            }),
            "at tick {n}"
        );
    }
}

/// A reading takes no input and steps nothing: reading `times` times between steps changes no reading and no later
/// output.
pub fn reading_is_pure<'a, M>(make: impl Fn() -> M, times: usize, input: &[M::In<'a>])
where
    M: Readout,
    M::In<'a>: Copy,
    M::Out: PartialEq + Debug,
    M::Reading: PartialEq + Debug,
{
    let (mut read, mut once) = (make(), make());
    let (mut r, mut o) = (Mint::new(), Mint::new());
    for (n, &x) in input.iter().enumerate() {
        let reading = once.reading();
        for _ in 0..times {
            assert_eq!(read.reading(), reading, "reading again at tick {n}");
        }
        assert_eq!(r.step(&mut read, x), o.step(&mut once, x), "at tick {n}");
    }
}

/// One tick of a live run as a replay needs it: the input the machine was given, which holds what each crossing
/// read, and what the machine answered and showed.
#[derive(Clone, Copy, Debug)]
pub struct Recorded<I, O, R> {
    pub input: I,
    pub output: O,
    pub observed: R,
}

/// Replay is exact: a machine made as the live one was and stepped on the recorded inputs answers and shows what the
/// live one did at every tick.
pub fn replay_is_exact<'a, M, R>(
    make: impl Fn() -> M,
    observe: impl Fn(&M) -> R,
    tape: &[Recorded<M::In<'a>, M::Out, R>],
) where
    M: Machine,
    M::In<'a>: Copy,
    M::Out: PartialEq + Debug,
    R: PartialEq + Debug,
{
    let mut machine = make();
    let mut mint = Mint::new();
    for (n, tick) in tape.iter().enumerate() {
        assert_eq!(
            mint.step(&mut machine, tick.input),
            tick.output,
            "output at tick {n}"
        );
        assert_eq!(observe(&machine), tick.observed, "observed at tick {n}");
    }
}

/// The fixed step's count depends on the elapsed time alone, not on how it is split into advances: after the
/// advances in `elapsed_ns`, the ticks stepped and dropped are `⌊E·RATE/10⁹⌋` for their sum `E`, and the alpha is
/// what is left of a tick.
pub fn fixed_step_ignores_the_split<C: Periodic>(make: impl Fn() -> Fixed<C>, elapsed_ns: &[u64]) {
    let mut fixed = make();
    let (mut counted, mut sum) = (0u128, 0u128);
    let mut alpha = 0.0;
    for &elapsed in elapsed_ns {
        let due = fixed.advance(elapsed);
        counted += due.ticks.len() as u128 + u128::from(due.dropped);
        sum += u128::from(elapsed);
        alpha = due.alpha.get();
    }
    let owed = sum * u128::from(C::RATE);
    assert_eq!(counted, owed / 1_000_000_000, "ticks for {sum} ns");
    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
    let left = ((owed % 1_000_000_000) as f64 / 1e9) as f32;
    assert_eq!(alpha.to_bits(), left.to_bits(), "alpha for {sum} ns");
}

/// After any steps, `reset` makes no allocation and gives a machine that answers as one just made: the same outputs,
/// and the same observation (its reading, or `()`) after each step.
pub fn reset_is_fresh<'a, M, R>(
    make: impl Fn() -> M,
    observe: impl Fn(&M) -> R,
    before: &[M::In<'a>],
    after: &[M::In<'a>],
) where
    M: Machine + Reset,
    M::In<'a>: Copy,
    M::Out: PartialEq + Debug,
    R: PartialEq + Debug,
{
    let (mut used, mut fresh) = (make(), make());
    let mut runner = Mint::new();
    for &x in before {
        runner.step(&mut used, x);
    }
    let ((), taken) = allocations(|| used.reset());
    assert_eq!(taken, 0, "reset allocates");
    let mut again = Mint::new();
    for (n, &x) in after.iter().enumerate() {
        assert_eq!(
            runner.step(&mut used, x),
            again.step(&mut fresh, x),
            "at tick {n}"
        );
        assert_eq!(observe(&used), observe(&fresh), "observed at tick {n}");
    }
}
