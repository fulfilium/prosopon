//! What can be said of a circuit without running it: the delay from one layer to another.

use clocked::wiring::Delay;

use crate::circuit::{Circuit, Faces, Node};
use crate::layer::Id;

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
}
