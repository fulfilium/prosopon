//! Candidate one's library: machines wired by combinators, each handed its state.

use std::marker::PhantomData;

use crate::{Clock, Prev};

/// Candidate one's library: a machine as a description, `&self`, and a state it is handed, so the combinators
/// below build the product of the parts' states.
pub trait Arrow {
    type Clock: Clock;
    type In;
    type Out;
    type State;

    fn start(&self) -> Self::State;
    fn step(&self, state: &mut Self::State, input: Self::In) -> Self::Out;

    fn then<B>(self, next: B) -> Then<Self, B>
    where
        Self: Sized,
        B: Arrow<Clock = Self::Clock, In = Self::Out>,
    {
        Then(self, next)
    }

    fn beside<B>(self, other: B) -> Beside<Self, B>
    where
        Self: Sized,
        B: Arrow<Clock = Self::Clock>,
    {
        Beside(self, other)
    }
}

pub struct Lift<C, I, F>(F, PhantomData<fn(I) -> C>);
pub struct Mealy<C, I, S, F>(S, F, PhantomData<fn(I) -> C>);
pub struct Then<A, B>(A, B);
pub struct Beside<A, B>(A, B);
pub struct Feedback<M, Z>(M, Z);

/// A machine with no state: `f` at every tick.
pub fn lift<C: Clock, I, O, F: Fn(I) -> O>(f: F) -> Lift<C, I, F> {
    Lift(f, PhantomData)
}

/// A machine from its state at rest and its step.
pub fn mealy<C: Clock, I, O, S: Clone, F: Fn(&mut S, I) -> O>(rest: S, f: F) -> Mealy<C, I, S, F> {
    Mealy(rest, f, PhantomData)
}

/// `m` with its second output fed back as its second input one tick later; `first` is the input of tick 0.
pub fn feedback<I, O, Z: Copy, M: Arrow<In = (I, Prev<Z>), Out = (O, Z)>>(
    m: M,
    first: Z,
) -> Feedback<M, Z> {
    Feedback(m, first)
}

impl<C: Clock, I, O, F: Fn(I) -> O> Arrow for Lift<C, I, F> {
    type Clock = C;
    type In = I;
    type Out = O;
    type State = ();
    fn start(&self) {}
    fn step(&self, (): &mut (), input: I) -> O {
        (self.0)(input)
    }
}

impl<C: Clock, I, O, S: Clone, F: Fn(&mut S, I) -> O> Arrow for Mealy<C, I, S, F> {
    type Clock = C;
    type In = I;
    type Out = O;
    type State = S;
    fn start(&self) -> S {
        self.0.clone()
    }
    fn step(&self, state: &mut S, input: I) -> O {
        (self.1)(state, input)
    }
}

impl<A: Arrow, B: Arrow<Clock = A::Clock, In = A::Out>> Arrow for Then<A, B> {
    type Clock = A::Clock;
    type In = A::In;
    type Out = B::Out;
    type State = (A::State, B::State);
    fn start(&self) -> Self::State {
        (self.0.start(), self.1.start())
    }
    fn step(&self, (a, b): &mut Self::State, input: A::In) -> B::Out {
        self.1.step(b, self.0.step(a, input))
    }
}

impl<A: Arrow, B: Arrow<Clock = A::Clock>> Arrow for Beside<A, B> {
    type Clock = A::Clock;
    type In = (A::In, B::In);
    type Out = (A::Out, B::Out);
    type State = (A::State, B::State);
    fn start(&self) -> Self::State {
        (self.0.start(), self.1.start())
    }
    fn step(&self, (a, b): &mut Self::State, (x, y): Self::In) -> Self::Out {
        (self.0.step(a, x), self.1.step(b, y))
    }
}

impl<I, O, Z: Copy, M: Arrow<In = (I, Prev<Z>), Out = (O, Z)>> Arrow for Feedback<M, Z> {
    type Clock = M::Clock;
    type In = I;
    type Out = O;
    type State = (M::State, Z);
    fn start(&self) -> Self::State {
        (self.0.start(), self.1)
    }
    fn step(&self, (m, z): &mut Self::State, input: I) -> O {
        let (out, next) = self.0.step(m, (input, Prev::new(*z)));
        *z = next;
        out
    }
}
