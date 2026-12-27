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

use crate::wiring::{Delay, Wire};
use crate::{Fixed, Full, Keyed, Machine, Mint, Part, Periodic, Pipe, Prev, Readout, Reset};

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

/// Plays every order of at most `turns` of the `moves` from `state`. `check` sees each state with the moves that led to
/// it, and `state` first, with none.
pub fn every_order<S: Clone, T: Copy>(
    state: &S,
    moves: &[T],
    turns: usize,
    play: &impl Fn(&mut S, T),
    check: &mut impl FnMut(&S, &[T]),
) {
    fn from<S: Clone, T: Copy>(
        state: &S,
        moves: &[T],
        turns: usize,
        play: &impl Fn(&mut S, T),
        check: &mut impl FnMut(&S, &[T]),
        played: &mut Vec<T>,
    ) {
        check(state, played);
        if played.len() == turns {
            return;
        }
        for &turn in moves {
            let mut next = state.clone();
            played.push(turn);
            play(&mut next, turn);
            from(&next, moves, turns, play, check, played);
            played.pop();
        }
    }
    from(state, moves, turns, play, check, &mut Vec::new());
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
    M::In<'a>: Clone,
    M::Out: PartialEq + Debug,
    M::Reading: PartialEq + Debug,
{
    let (mut read, mut once) = (make(), make());
    let (mut r, mut o) = (Mint::new(), Mint::new());
    for (n, x) in input.iter().enumerate() {
        let reading = once.reading();
        for _ in 0..times {
            assert_eq!(read.reading(), reading, "reading again at tick {n}");
        }
        assert_eq!(
            r.step(&mut read, x.clone()),
            o.step(&mut once, x.clone()),
            "at tick {n}"
        );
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

/// The tape of `machine` run live from tick 0 on `input`, as [`replay_is_exact`] takes it.
pub fn recorded<'a, M: Machine, R>(
    mut machine: M,
    observe: impl Fn(&M) -> R,
    input: &[M::In<'a>],
) -> Vec<Recorded<M::In<'a>, M::Out, R>>
where
    M::In<'a>: Clone,
{
    let mut mint = Mint::new();
    input
        .iter()
        .map(|x| Recorded {
            input: x.clone(),
            output: mint.step(&mut machine, x.clone()),
            observed: observe(&machine),
        })
        .collect()
}

/// Replay is exact: a machine made as the live one was and stepped on the recorded inputs answers and shows what the
/// live one did at every tick.
pub fn replay_is_exact<'a, M, R>(
    make: impl Fn() -> M,
    observe: impl Fn(&M) -> R,
    tape: &[Recorded<M::In<'a>, M::Out, R>],
) where
    M: Machine,
    M::In<'a>: Clone,
    M::Out: PartialEq + Debug,
    R: PartialEq + Debug,
{
    let mut machine = make();
    let mut mint = Mint::new();
    for (n, tick) in tape.iter().enumerate() {
        assert_eq!(
            mint.step(&mut machine, tick.input.clone()),
            tick.output,
            "output at tick {n}"
        );
        assert_eq!(observe(&machine), tick.observed, "observed at tick {n}");
    }
}

/// A block may be cut anywhere: running the parts one after another is running the whole, in the outputs and in what is
/// observed afterwards. `parts` are the lengths of the parts from the start of `input`, and what they leave is the last
/// part. A machine that does not override [`Machine::run`] keeps this; an override must not show where a block ends.
pub fn blocks_join<'a, M, R>(
    make: impl Fn() -> M,
    observe: impl Fn(&M) -> R,
    input: &[M::In<'a>],
    parts: &[usize],
) where
    M: Machine,
    M::In<'a>: Copy,
    M::Out: Default + Clone + PartialEq + Debug,
    R: PartialEq + Debug,
{
    let blank = vec![M::Out::default(); input.len()];
    let (mut whole, mut wanted) = (make(), blank.clone());
    whole.run(Mint::new().block(input.len()), input, &mut wanted);

    let (mut cut, mut got) = (make(), blank);
    let mut rest = Mint::new().block(input.len());
    let mut at = 0;
    for &len in parts {
        let (part, left) = rest.split_at(len);
        cut.run(part, &input[at..at + len], &mut got[at..at + len]);
        (rest, at) = (left, at + len);
    }
    cut.run(rest, &input[at..], &mut got[at..]);

    assert_eq!(got, wanted, "outputs of the parts and of the whole");
    assert_eq!(observe(&cut), observe(&whole), "observed after the parts");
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

/// The delay that a machine describes is the delay it has: after the ticks before `at`, a second machine hears
/// `changed` in the place of `input[at]`, and the first output that differs is as many ticks later as
/// [`Wiring::delay`](crate::Wiring::delay) said of `from`; none differs where it said never, or said a delay that ends
/// past `input`. Give a change that the machine can hear, and `input` long enough after `at` for the delays that the test
/// is about. It asks for the measured delay exactly, and a description can rightly be shorter than that: where an array
/// or a record goes on one wire, a function ignores a name, or a machine is described as a router. A change that goes
/// that way fails here.
pub fn delay_is_as_described<'a, M>(
    mut make: impl FnMut() -> M,
    input: &[M::In<'a>],
    at: usize,
    from: Wire,
    changed: M::In<'a>,
) where
    M: Machine,
    M::In<'a>: Clone,
    M::Out: PartialEq,
{
    let (mut kept, mut other) = (make(), make());
    let mut run = Mint::new();
    let mut beside = Mint::new();
    for x in &input[..at] {
        run.step(&mut kept, x.clone());
        beside.step(&mut other, x.clone());
    }
    let described = kept.wiring().delay(from);
    let mut heard = Delay::Never;
    for (after, x) in (0..).zip(&input[at..]) {
        let x_or_changed = if after == 0 { &changed } else { x };
        let left = run.step(&mut kept, x.clone());
        if left != beside.step(&mut other, x_or_changed.clone()) {
            heard = Delay::After(after);
            break;
        }
    }
    let within = match described {
        Delay::After(ticks) if ticks >= (input.len() - at) as u64 => Delay::Never,
        within => within,
    };
    assert_eq!(
        within, heard,
        "the delay from {from:?}, described as {described:?}: within the input, heard"
    );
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
    M::In<'a>: Clone,
    M::Out: PartialEq + Debug,
    R: PartialEq + Debug,
{
    let (mut used, mut fresh) = (make(), make());
    let mut runner = Mint::new();
    for x in before {
        runner.step(&mut used, x.clone());
    }
    let ((), taken) = allocations(|| used.reset());
    assert_eq!(taken, 0, "reset allocates");
    let mut again = Mint::new();
    for (n, x) in after.iter().enumerate() {
        assert_eq!(
            runner.step(&mut used, x.clone()),
            again.step(&mut fresh, x.clone()),
            "at tick {n}"
        );
        assert_eq!(observe(&used), observe(&fresh), "observed at tick {n}");
    }
}

/// Child `k` of a composite part, as [`locality`] sees it: the match that picks `k`'s events and outputs out of the
/// parent's, and the getter that picks `k`'s reading out of the parent's. Each answers `None` for what is not `k`'s.
pub struct Route<E, O, R> {
    pub event: E,
    pub output: O,
    pub reading: R,
}

/// Locality: an event for one child steps that child alone, as it would step on its own, and an event for another
/// child leaves it as it was. `child` is the parent's child `k` as the parent holds it at the start, lent `child_lent`
/// when the parent is lent `lent`. Stepped alone on the events `route` picks out of `events`, it answers and reads as
/// the parent shows it: after every tick, the route's reading of the parent is the child's reading, and the route's
/// output of the parent is the child's output when the event was the child's, and nothing when it was not.
pub fn locality<'a, P, C>(
    parent: P,
    child: C,
    lent: P::Lent<'a>,
    child_lent: C::Lent<'a>,
    route: &Route<
        impl Fn(P::Ev) -> Option<C::Ev>,
        impl Fn(P::Out) -> Option<C::Out>,
        impl Fn(P::Reading) -> Option<C::Reading>,
    >,
    events: &[P::Ev],
) where
    P: Part,
    C: Part<Clock = P::Clock>,
    P::Lent<'a>: Copy,
    C::Lent<'a>: Copy,
    P::Ev: Clone,
    C::Out: PartialEq + Debug,
    C::Reading: PartialEq + Debug,
{
    let (mut parent, mut child) = (parent, child);
    let (mut p, mut c) = (Mint::new(), Mint::new());
    assert_eq!(
        (route.reading)(parent.reading()),
        Some(child.reading()),
        "read at the start"
    );
    for (n, event) in events.iter().enumerate() {
        let out = p.step(&mut parent, (lent, event.clone()));
        let alone = (route.event)(event.clone()).map(|e| c.step(&mut child, (child_lent, e)));
        assert_eq!((route.output)(out), alone, "output at tick {n}");
        assert_eq!(
            (route.reading)(parent.reading()),
            Some(child.reading()),
            "read at tick {n}"
        );
    }
}

/// Interchange: after `before`, stepping `a` then `b` and stepping `b` then `a` answer each event alike and leave
/// equal readings. Two events for different children commute.
pub fn events_commute<'a, P>(
    make: impl Fn() -> P,
    lent: P::Lent<'a>,
    before: &[P::Ev],
    a: &P::Ev,
    b: &P::Ev,
) where
    P: Part,
    P::Lent<'a>: Copy,
    P::Ev: Clone,
    P::Out: PartialEq + Debug,
    P::Reading: PartialEq + Debug,
{
    let after = |first: &P::Ev, second: &P::Ev| {
        let mut part = make();
        let mut mint = Mint::new();
        for event in before {
            mint.step(&mut part, (lent, event.clone()));
        }
        let one = mint.step(&mut part, (lent, first.clone()));
        let two = mint.step(&mut part, (lent, second.clone()));
        (one, two, part.reading())
    };
    let (a_first, b_second, ab) = after(a, b);
    let (b_first, a_second, ba) = after(b, a);
    assert_eq!(a_first, a_second, "the first event's output");
    assert_eq!(b_second, b_first, "the second event's output");
    assert_eq!(ab, ba, "the reading after both");
}

/// Two keyed lists that answer every event in `probe` alike and read alike after each.
fn keyed_agree<K, M, S, const N: usize>(
    left: Keyed<K, M, S, N>,
    right: Keyed<K, M, S, N>,
    store: &S,
    probe: &[(K, M::Ev)],
) where
    K: Ord + Clone + Debug,
    M: Part,
    S: ?Sized + 'static,
    M::Ev: Clone,
    M::Out: PartialEq + Debug,
    M::Reading: PartialEq + Debug,
{
    let shape = |keyed| Shape {
        machine: keyed,
        input: |event| (store, event),
        output: identity,
        observe: Readout::reading,
    };
    agree(shape(left), shape(right), probe);
}

/// Reconciling to `keys` twice leaves the list as reconciling once does.
pub fn reconcile_is_idempotent<K, M, S, const N: usize>(
    make: impl Fn() -> Keyed<K, M, S, N>,
    store: &S,
    keys: &[K],
    probe: &[(K, M::Ev)],
) where
    K: Ord + Clone + Debug,
    M: Part,
    S: ?Sized + 'static,
    M::Ev: Clone,
    M::Out: PartialEq + Debug,
    M::Reading: PartialEq + Debug,
{
    let (mut once, mut twice) = (make(), make());
    let first = once.reconcile(keys.iter().cloned());
    assert_eq!(twice.reconcile(keys.iter().cloned()), first, "the first");
    assert_eq!(twice.reconcile(keys.iter().cloned()), first, "the second");
    keyed_agree(once, twice, store, probe);
}

/// The order of the keys changes no part: reconciling to `keys` and to `reordered`, the same keys in another order,
/// leaves the same list.
pub fn reconcile_ignores_order<K, M, S, const N: usize>(
    make: impl Fn() -> Keyed<K, M, S, N>,
    store: &S,
    keys: &[K],
    reordered: &[K],
    probe: &[(K, M::Ev)],
) where
    K: Ord + Clone + Debug,
    M: Part,
    S: ?Sized + 'static,
    M::Ev: Clone,
    M::Out: PartialEq + Debug,
    M::Reading: PartialEq + Debug,
{
    let (mut one, mut other) = (make(), make());
    assert_eq!(
        one.reconcile(keys.iter().cloned()),
        other.reconcile(reordered.iter().cloned())
    );
    keyed_agree(one, other, store, probe);
}

/// Reconciling to `keys` and stepping `event`, whose key is among them and was held before, commute.
pub fn reconcile_commutes_with_step<K, M, S, const N: usize>(
    make: impl Fn() -> Keyed<K, M, S, N>,
    store: &S,
    keys: &[K],
    event: &(K, M::Ev),
    probe: &[(K, M::Ev)],
) where
    K: Ord + Clone + Debug,
    M: Part,
    S: ?Sized + 'static,
    M::Ev: Clone,
    M::Out: PartialEq + Debug,
    M::Reading: PartialEq + Debug,
{
    let (mut first, mut then) = (make(), make());
    let (mut f, mut t) = (Mint::new(), Mint::new());
    let reconciled = first.reconcile(keys.iter().cloned());
    let out = f.step(&mut first, (store, event.clone()));
    assert_eq!(
        t.step(&mut then, (store, event.clone())),
        out,
        "the step's output"
    );
    assert_eq!(then.reconcile(keys.iter().cloned()), reconciled);
    keyed_agree(first, then, store, probe);
}

/// A new key's part is a fresh one: after reconciling to `keys` with `new` among them and not held before, the part
/// at `new` reads, answers and steps as `fresh()` does, by [`locality`] over `events`.
pub fn new_key_is_fresh<K, M, S, const N: usize>(
    make: impl Fn() -> Keyed<K, M, S, N>,
    fresh: impl Fn() -> M,
    store: &S,
    keys: &[K],
    new: &K,
    events: &[(K, M::Ev)],
) where
    K: Ord + Clone + Debug,
    M: Part,
    S: ?Sized + 'static,
    for<'t> M::Lent<'t>: Copy,
    M::Ev: Clone,
    M::Out: PartialEq + Debug,
    M::Reading: PartialEq + Debug,
{
    let mut keyed = make();
    assert!(
        !keyed.reading().contains_key(new),
        "the new key is not held before"
    );
    assert_eq!(keyed.reconcile(keys.iter().cloned()), Ok::<(), Full<K>>(()));
    let lent = (keyed.lend)(store, new).expect("the store has an entry for the new key");
    locality(
        keyed,
        fresh(),
        store,
        lent,
        &Route {
            event: |(key, event)| (key == *new).then_some(event),
            output: |out: Result<(K, M::Out), _>| {
                out.ok().and_then(|(key, out)| (key == *new).then_some(out))
            },
            reading: |mut reading: std::collections::BTreeMap<K, M::Reading>| reading.remove(new),
        },
        events,
    );
}
