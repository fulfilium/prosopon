//! The laws a machine keeps, as functions a test calls with its own machines and inputs. Rust cannot state an
//! equation in a trait bound, so a machine shows it is one by passing these.

use std::convert::identity;
use std::fmt::Debug;
use std::marker::PhantomData;

use crate::{Clock, Machine, Pipe, Prev, Reset, Runner, Tick};

/// Steps `left` and `right` on one input each tick, from tick 0, and checks their outputs agree.
fn agree<L: Machine, R: Machine<Clock = L::Clock>, X: Copy, O: PartialEq + Debug>(
    mut left: L,
    mut right: R,
    input: &[X],
    on_left: impl Fn(X) -> L::In,
    on_right: impl Fn(X) -> R::In,
    from_left: impl Fn(L::Out) -> O,
    from_right: impl Fn(R::Out) -> O,
) {
    let (mut l, mut r) = (Runner::default(), Runner::default());
    for &x in input {
        assert_eq!(
            from_left(l.step(&mut left, on_left(x))),
            from_right(r.step(&mut right, on_right(x)))
        );
    }
}

/// `(a ▷ b) ▷ c = a ▷ (b ▷ c)`.
pub fn pipe_associates<A, B, C>(
    a: impl Fn() -> A,
    b: impl Fn() -> B,
    c: impl Fn() -> C,
    input: &[A::In],
) where
    A: Machine,
    A::In: Copy,
    B: Machine<Clock = A::Clock, In = A::Out>,
    C: Machine<Clock = A::Clock, In = B::Out>,
    C::Out: PartialEq + Debug,
{
    agree(
        Pipe(Pipe(a(), b()), c()),
        Pipe(a(), Pipe(b(), c())),
        input,
        identity,
        identity,
        identity,
        identity,
    );
}

/// `(a ⊗ b) ⊗ c ≅ a ⊗ (b ⊗ c)`, up to the reshaping of pairs on input and output.
pub fn product_associates<A, B, C>(
    a: impl Fn() -> A,
    b: impl Fn() -> B,
    c: impl Fn() -> C,
    input: &[(A::In, B::In, C::In)],
) where
    A: Machine,
    B: Machine<Clock = A::Clock>,
    C: Machine<Clock = A::Clock>,
    (A::In, B::In, C::In): Copy,
    (A::Out, B::Out, C::Out): PartialEq + Debug,
{
    agree(
        ((a(), b()), c()),
        (a(), (b(), c())),
        input,
        |(x, y, z)| ((x, y), z),
        |(x, y, z)| (x, (y, z)),
        |((x, y), z)| (x, y, z),
        |(x, (y, z))| (x, y, z),
    );
}

/// The machine on `()`: no state, nothing in or out.
struct Unit<C>(PhantomData<fn() -> C>);

impl<C: Clock> Machine for Unit<C> {
    type Clock = C;
    type In = ();
    type Out = ();
    fn step(&mut self, _: Tick<C>, (): ()) {}
}

/// `a ⊗ unit ≅ a`.
pub fn product_has_unit<A>(a: impl Fn() -> A, input: &[A::In])
where
    A: Machine,
    A::In: Copy,
    A::Out: PartialEq + Debug,
{
    agree(
        (a(), Unit(PhantomData)),
        a(),
        input,
        |x| (x, ()),
        identity,
        |(x, ())| x,
        identity,
    );
}

/// `(a ▷ b) ⊗ (c ▷ d) = (a ⊗ c) ▷ (b ⊗ d)`.
pub fn pipe_interchanges_with_product<A, B, C, D>(
    a: impl Fn() -> A,
    b: impl Fn() -> B,
    c: impl Fn() -> C,
    d: impl Fn() -> D,
    input: &[(A::In, C::In)],
) where
    A: Machine,
    B: Machine<Clock = A::Clock, In = A::Out>,
    C: Machine<Clock = A::Clock>,
    D: Machine<Clock = A::Clock, In = C::Out>,
    (A::In, C::In): Copy,
    (B::Out, D::Out): PartialEq + Debug,
{
    agree(
        (Pipe(a(), b()), Pipe(c(), d())),
        Pipe((a(), c()), (b(), d())),
        input,
        identity,
        identity,
        identity,
        identity,
    );
}

/// A delay slides across a stateless map `f` on the fed-back wire: feeding `zₙ₋₁` through `f` into the step
/// answers as feeding `f(zₙ)` back, started at `f(z₋₁)`.
pub fn delay_slides<X: Copy, Z: Copy, O: PartialEq + Debug>(
    step: impl Fn(X, Z) -> (O, Z),
    f: impl Fn(Z) -> Z,
    first: Z,
    input: &[X],
) {
    let (mut before, mut after) = (Prev::new(first), Prev::new(f(first)));
    for &x in input {
        assert_eq!(
            before.feed(|z| step(x, f(z))),
            after.feed(|w| {
                let (out, z) = step(x, w);
                (out, f(z))
            })
        );
    }
}

/// After any steps, `reset` gives a machine that answers as one just made: the same outputs, and the same
/// observation (its reading, or `()`) after each step.
pub fn reset_is_fresh<M, R>(
    make: impl Fn() -> M,
    observe: impl Fn(&M) -> R,
    before: &[M::In],
    after: &[M::In],
) where
    M: Machine + Reset,
    M::In: Copy,
    M::Out: PartialEq + Debug,
    R: PartialEq + Debug,
{
    let (mut used, mut fresh) = (make(), make());
    let mut runner = Runner::default();
    for x in before {
        runner.step(&mut used, *x);
    }
    used.reset();
    let mut again = Runner::default();
    for x in after {
        assert_eq!(runner.step(&mut used, *x), again.step(&mut fresh, *x));
        assert_eq!(observe(&used), observe(&fresh));
    }
}
