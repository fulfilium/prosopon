//! What can be said of a circuit without running it: the delay from one layer to another, the work of a tick, and which
//! layers have the same value.

use std::collections::{BTreeMap, HashMap};

use clocked::Clock;
use clocked::wiring::Delay;

use crate::circuit::{Circuit, ClockName, Definition, Face, Faces, Node};
use crate::layer::{Id, Layer, Shape};
use crate::set::{Answers, Ask, Kind, Question, Set};

/// An answer for each layer that agrees with the answers for its parts, around the loops too. Each layer begins with `first`,
/// and rounds go over the table until one changes nothing. In a round a delay or a crossing hears what the round before gave
/// for its part, which may be later in the table, and another layer hears what this round gave.
///
/// `round` begins a round, and gives what answers for one layer. The rounds end when each of them only goes on in one
/// direction from `first`: a delay from `Never` to shorter ones, and classes from one that holds every layer to smaller
/// ones. Of all the answers that agree, the one they end at is the nearest to `first`.
fn closed<S: Set, A, R>(nodes: &[Node<S>], first: A, round: impl Fn() -> R) -> Vec<A>
where
    A: Copy + PartialEq,
    R: FnMut(Id, &Node<S>, &dyn Fn(Id) -> A) -> A,
{
    let mut last = vec![first; nodes.len()];
    loop {
        let mut answer = round();
        let mut now = Vec::with_capacity(nodes.len());
        for (at, node) in nodes.iter().enumerate() {
            let heard = if node.is_cut() { &last } else { &now };
            let answered = answer(Id(at), node, &|part| heard[part.0]);
            now.push(answered);
        }
        if now == last {
            return now;
        }
        last = now;
    }
}

/// The class of each layer of two tables without calls whose inputs are the same, those of `new` after those of `old`. A
/// class is called by its first layer. A layer that hears `part` hears the class of `heard(part)`, which stands no later.
pub(crate) fn classes<S: Set>(
    old: &[Node<S>],
    new: &[Node<S>],
    heard: impl Fn(Id) -> Id,
) -> Vec<Id> {
    let olds = old.len();
    let moved = new.iter();
    let moved = moved.map(|node| node.moved(&|part| Id(olds + part.0)));
    let nodes: Vec<Node<S>> = old.iter().cloned().chain(moved).collect();
    closed(&nodes, Id(0), || {
        let mut firsts = HashMap::new();
        let heard = &heard;
        move |id: Id, node: &Node<S>, class: &dyn Fn(Id) -> Id| {
            // The inputs are the first layers of a table, so two tables with the same faces have them at the same places.
            let input = matches!(node.shape(), Shape::Input)
                .then(|| id.0.checked_sub(olds).unwrap_or(id.0));
            let node = node.moved(&|part| class(heard(part)));
            *firsts.entry((input, node)).or_insert(id)
        }
    })
}

/// What the work asks of an operation.
pub trait Counted {
    /// How many operations it takes in all of its places, which are `places`.
    fn count(&self, places: usize) -> usize;
}

/// A set whose circuits have their work counted: each operation is [`Counted`].
pub trait Counts: Answers<Count> {}

impl<S: Answers<Count>> Counts for S {}

/// The operations of a layer in all of its places.
#[derive(Clone, Copy)]
pub struct Count {
    places: usize,
}

impl<S: Set> Question<S> for Count {
    type Answer = usize;
}

impl<S: Set, K: Kind<S>> Ask<S, K> for Count
where
    K::Operation: Counted,
{
    fn ask(self, layer: &Layer<S, K>) -> usize {
        match layer {
            Layer::Is(_)
            | Layer::Input
            | Layer::Earlier { .. }
            | Layer::Each(..)
            | Layer::Output { .. } => 0,
            Layer::Choose { .. } => self.places,
            Layer::Operation(operation) => operation.count(self.places),
        }
    }
}

/// What [`Circuit::same`] answers: layers of two circuits written out, and these two circuits.
pub struct Same<S: Set, F: Faces<S>> {
    pub old: Circuit<S, F>,
    pub new: Circuit<S, F>,
    /// Layers of `new`, each with the first layer of `old` that is the same.
    pub layers: BTreeMap<Id, Id>,
}

impl<S: Set> Definition<S> {
    /// How many ticks pass before a change of `from` can be heard in `to`, over the ticks of all its clocks in the order in
    /// which they come. On one clock it is the delay of a [`Wiring`](clocked::wiring::Wiring): a `delay` is one tick and
    /// another layer none. A `latest` is one too, because it hears the ticks before its own.
    ///
    /// ```
    /// use circuits::{On, delay, numbers::Circuit};
    /// use clocked::wiring::Delay;
    /// struct Sound;
    /// impl clocked::Clock for Sound {}
    ///
    /// let string = Circuit::<On<Sound, (f32, f32, f32), f32>>::new(
    ///     "string",
    ///     (("cos", "sin", "kick"), "out"),
    ///     |p, (cos, sin, kick)| {
    ///         p.feedback((delay(0.0), delay(0.0)), |(v, s)| {
    ///             let hit = s - kick;
    ///             let out = v * sin + hit * cos;
    ///             ((v * cos - hit * sin, out), v)
    ///         })
    ///     },
    /// );
    /// let (out, _) = string.outputs().next().unwrap();
    /// for (input, name) in string.inputs() {
    ///     assert_eq!(string.delay(input, out), Delay::After(1), "{name}");
    /// }
    /// assert_eq!(string.delay(out, string.inputs().next().unwrap().0), Delay::Never);
    /// ```
    ///
    /// Between two clocks, with a `latest` and then a `delay`:
    ///
    /// ```
    /// # use circuits::{On, delay, latest, numbers::Circuit};
    /// # use clocked::wiring::Delay;
    /// # struct Sound;
    /// # struct Frame;
    /// # impl clocked::Clock for Sound {}
    /// # impl clocked::Clock for Frame {}
    /// let hand = Circuit::<(On<Frame, f32, ()>, On<Sound, (), (f32, f32)>)>::new(
    ///     "hand",
    ///     (("force", ()), ((), ("heard", "late"))),
    ///     |_, (force, ())| {
    ///         let heard = latest(0.0).of(force);
    ///         ((), (heard, delay(0.0).of(heard)))
    ///     },
    /// );
    /// let (force, _) = hand.inputs().next().unwrap();
    /// let delays: Vec<_> = hand.outputs().map(|(out, _)| hand.delay(force, out)).collect();
    /// assert_eq!(delays, [Delay::After(1), Delay::After(2)]);
    /// ```
    #[must_use]
    pub fn delay(&self, from: Id, to: Id) -> Delay {
        let (written, went) = self.written_out_from();
        let (from, to) = (went.layers[from.0], went.layers[to.0]);
        let table = &written.table;
        let delays = closed(&table.nodes, Delay::Never, || {
            |id, node: &Node<S>, heard: &dyn Fn(Id) -> Delay| {
                if id == from {
                    return Delay::After(0);
                }
                let parts = table.parts(id).into_iter().map(heard);
                let through = parts.min().unwrap_or(Delay::Never);
                through + Delay::After(u64::from(node.is_cut()))
            }
        });
        delays[to.0]
    }
}

impl<S: Set, F: Faces<S>> Circuit<S, F> {
    /// How many operations a tick of `C` takes, at one for each place of a layer: a choice is one, and the set says what
    /// each of its own is. Of numbers, a sum of `n` places is `n - 1`, for each run that it sums, and each other operation is one. What only brings a
    /// value has none. A layer counts once, however many layers it is a part of. One that no output hears
    /// counts too, because a run computes it, though the text of the circuit leaves it out.
    ///
    /// ```
    /// use circuits::{On, delay, numbers::Circuit};
    /// struct Sound;
    /// struct Frame;
    /// impl clocked::Clock for Sound {}
    /// impl clocked::Clock for Frame {}
    ///
    /// let bank = Circuit::<(On<Sound, ([f32; 8], f32), f32>, On<Frame, f32, f32>)>::new(
    ///     "bank",
    ///     ((("gain", "a"), "out"), ("square", "side")),
    ///     |_, ((gain, a), square)| {
    ///         let half = a * 0.5;
    ///         ((gain * (half + half).each()).sum(), square.sqrt())
    ///     },
    /// );
    /// // `half`, the sum of two of them, eight products and seven sums.
    /// assert_eq!(bank.work::<Sound, _>(), 1 + 1 + 8 + 7);
    /// assert_eq!(bank.work::<Frame, _>(), 1);
    /// ```
    #[must_use]
    pub fn work<C: Clock, P>(&self) -> usize
    where
        S: Counts,
        F: Face<S, C, P>,
    {
        let circuit = self.written_out();
        let clock = ClockName::of::<C>();
        let nodes = circuit.layers().filter(|(_, node)| node.clock == clock);
        nodes
            .map(|(_, node)| {
                let places = node.places;
                S::answer(&node.layer, Count { places })
            })
            .sum()
    }

    /// The layers of `new` that have the same value as a layer of `self` at each tick of their clock, whatever goes in, each
    /// with the first such layer of `self`. They are on one clock, with the same number of places. `c.same(&c)`
    /// gives each layer of `c` the first layer of its class.
    ///
    /// A layer is the same as another when the two are written the same way of parts that are the same, so a layer of `new`
    /// that is not here may still have the value of one of `self`.
    ///
    /// A layer stays the same when it is moved into a definition, because the layers are those of the two circuits
    /// [written out](Circuit::written_out), where each call has its own. The answer has these two circuits.
    ///
    /// ```
    /// use circuits::{On, Same, delay, numbers::Circuit};
    /// struct Sound;
    /// impl clocked::Clock for Sound {}
    ///
    /// let counts = |step: f32| {
    ///     Circuit::<On<Sound, (), (f32, f32)>>::new("counts", ((), ("ones", "steps")), |p, ()| {
    ///         let count = |step| p.feedback(delay(0.0_f32), |n| (n + step, n));
    ///         (count(1.0), count(step))
    ///     })
    /// };
    /// let Same { old, new, layers } = counts(2.0).same(&counts(3.0));
    /// let outputs: Vec<_> = old.outputs().zip(new.outputs()).collect();
    /// let [((ones, _), (new_ones, _)), (_, (new_steps, _))] = outputs[..] else { panic!() };
    /// assert_eq!(layers.get(&new_ones), Some(&ones));
    /// assert_eq!(layers.get(&new_steps), None);
    /// ```
    #[must_use]
    pub fn same(&self, new: &Self) -> Same<S, F> {
        let (old, new) = (self.written_out(), new.written_out());
        let olds = old.layers().count();
        let classes = classes(&old.table.nodes, &new.table.nodes, |layer| layer);
        let of_new = classes[olds..].iter().enumerate();
        let layers = of_new
            .filter(|(_, class)| class.0 < olds)
            .map(|(at, class)| (Id(at), *class))
            .collect();
        Same { old, new, layers }
    }
}
