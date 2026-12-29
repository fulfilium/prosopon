//! What can be said of a circuit without running it: the delay from one layer to another, the work of a tick, and which
//! layers have the same value.

use std::collections::{BTreeMap, HashMap};

use clocked::Clock;
use clocked::wiring::Delay;

use crate::circuit::{Circuit, ClockName, Face, Faces, Node};
use crate::layer::{Id, Layer, Narrow, Number, Term, Truth, Wide};

/// The greatest answer for each layer that agrees with the answers for its parts, around the loops too. Each layer begins
/// with `greatest`, and rounds go over the table until one changes nothing. In a round a delay or a crossing hears what the
/// round before gave for its part, which may be later in the table, and another layer hears what this round gave.
///
/// `round` begins a round, and gives what answers for one layer. The answer may not become greater when those of the parts
/// become less.
fn closed<A, R>(nodes: &[Node], greatest: A, round: impl Fn() -> R) -> Vec<A>
where
    A: Copy + PartialEq,
    R: FnMut(Id, &Node, &dyn Fn(Id) -> A) -> A,
{
    let mut last = vec![greatest; nodes.len()];
    loop {
        let mut answer = round();
        let mut now = Vec::with_capacity(nodes.len());
        for (at, node) in nodes.iter().enumerate() {
            let heard = if node.layer.kept().is_some() {
                &last
            } else {
                &now
            };
            let answered = answer(Id(at), node, &|part| heard[part.0]);
            now.push(answered);
        }
        if now == last {
            return now;
        }
        last = now;
    }
}

impl<F: Faces> Circuit<F> {
    /// How many ticks pass before a change of `from` can be heard in `to`, over the ticks of all its clocks in the order in
    /// which they come. On one clock it is the delay of a [`Wiring`](clocked::wiring::Wiring): a `delay` is one tick and
    /// another layer none. A `latest` is one too, because it hears the ticks before its own.
    ///
    /// ```
    /// use circuits::{Circuit, On, delay};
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
    #[must_use]
    pub fn delay(&self, from: Id, to: Id) -> Delay {
        let delays = closed(&self.table.nodes, Delay::Never, || {
            |id, node: &Node, heard: &dyn Fn(Id) -> Delay| {
                if id == from {
                    return Delay::After(0);
                }
                let parts = node.layer.parts().into_iter().map(heard);
                let through = parts.min().unwrap_or(Delay::Never);
                through + Delay::After(u64::from(node.layer.kept().is_some()))
            }
        });
        delays[to.0]
    }

    /// How many operations on numbers and truths a tick of `C` takes, at one for each place of a layer: `+ - * /`, `root`,
    /// `floor`, `exponent`, `scale`, a change of kind, a comparison and a choice. A sum of `n` places has `n - 1`. What
    /// only brings a value has none. A layer counts once, however many layers it is a part of.
    ///
    /// ```
    /// use circuits::{Circuit, On, delay};
    /// struct Sound;
    /// impl clocked::Clock for Sound {}
    ///
    /// let bank = Circuit::<On<Sound, ([f32; 8], f32), f32>>::new(
    ///     "bank",
    ///     (("gain", "a"), "out"),
    ///     |_, (gain, a)| {
    ///         let half = a * 0.5;
    ///         (gain * (half + half).each()).sum()
    ///     },
    /// );
    /// // `half`, the sum of two of them, eight products and seven sums.
    /// assert_eq!(bank.work::<Sound, _>(), 1 + 1 + 8 + 7);
    /// ```
    #[must_use]
    pub fn work<C: Clock, P>(&self) -> usize
    where
        F: Face<C, P>,
    {
        let clock = ClockName::of::<C>();
        let nodes = self.layers().filter(|(_, node)| node.clock == clock);
        nodes
            .map(|(_, node)| {
                node.places * operations(node.layer.read(|part| self.layer(part).places))
            })
            .sum()
    }

    /// The layers of `new` that have the same value as a layer of `self` at each tick of their clock, whatever goes in, each
    /// with the first such layer of `self`. They are on one clock, with the same number of places. Those of a circuit
    /// and itself are its classes.
    ///
    /// A layer is the same as another when the two are written the same way of parts that are the same, so a layer of `new`
    /// that is not here may still have the value of one of `self`.
    ///
    /// ```
    /// use circuits::{Circuit, On, delay};
    /// struct Sound;
    /// impl clocked::Clock for Sound {}
    ///
    /// let counts = |step: f32| {
    ///     Circuit::<On<Sound, (), (f32, f32)>>::new("counts", ((), ("ones", "steps")), |p, ()| {
    ///         let count = |step| p.feedback(delay(0.0_f32), |n| (n + step, n));
    ///         (count(1.0), count(step))
    ///     })
    /// };
    /// let (old, new) = (counts(2.0), counts(3.0));
    /// let same = old.same(&new);
    /// let outputs: Vec<_> = old.outputs().zip(new.outputs()).collect();
    /// let [((ones, _), (new_ones, _)), (_, (new_steps, _))] = outputs[..] else { panic!() };
    /// assert_eq!(same.get(&new_ones), Some(&ones));
    /// assert_eq!(same.get(&new_steps), None);
    /// ```
    #[must_use]
    pub fn same(&self, new: &Circuit<F>) -> BTreeMap<Id, Id> {
        let olds = self.table.nodes.len();
        let moved = new.table.nodes.iter().map(|node| Node {
            layer: node.layer.moved(|part| Id(olds + part.0)),
            ..*node
        });
        let nodes: Vec<Node> = self.table.nodes.iter().copied().chain(moved).collect();
        // A class is called by its first layer.
        let classes = closed(&nodes, Id(0), || {
            let mut firsts = HashMap::new();
            move |id: Id, node: &Node, heard: &dyn Fn(Id) -> Id| {
                // The inputs are the first layers of a table, so two tables with the same faces have them at the same places.
                let input = matches!(node.layer.term(), Some(Term::Input))
                    .then(|| id.0.checked_sub(olds).unwrap_or(id.0));
                // The text of a number is its own, with the sign of a zero, and all NaN have one.
                let written = format!("{:?}", node.layer.read(heard));
                *firsts
                    .entry((node.clock, node.places, input, written))
                    .or_insert(id)
            }
        });
        let of_new = classes[olds..].iter().enumerate();
        of_new
            .filter(|(_, class)| class.0 < olds)
            .map(|(at, class)| (Id(at), *class))
            .collect()
    }
}

/// The operations of one place of a layer, which has the number of places of each part in the place of the part.
fn operations(layer: Layer<usize, usize, usize>) -> usize {
    fn term<K>(term: &Term<K, usize, usize>) -> usize {
        match term {
            Term::Is(_) | Term::Input | Term::Earlier { .. } | Term::Each(_) => 0,
            Term::Choose { .. } => 1,
        }
    }
    fn number<K>(number: &Number<K, usize, usize>) -> usize {
        match number {
            Number::Term(of) => term(of),
            Number::Operation(..) | Number::Root(_) => 1,
            Number::Sum(places) => places.saturating_sub(1),
        }
    }
    match &layer {
        Layer::Narrow(Narrow::Number(of)) => number(of),
        Layer::Wide(Wide::Number(of)) => number(of),
        Layer::Truth(Truth::Term(of)) => term(of),
        Layer::Narrow(Narrow::OfWide(_))
        | Layer::Wide(Wide::OfNarrow(_) | Wide::Floor(_) | Wide::Exponent(_) | Wide::Scale(..))
        | Layer::Truth(Truth::Narrow(..) | Truth::Wide(..)) => 1,
    }
}
