//! The laws behaviours and painters keep, as functions a test calls with its own: the scene's part of the law kit
//! that `clocked::laws` holds for machines. Each panics when its law fails. [`painting_is_fresh`] counts allocations,
//! so it needs `clocked::laws::Counting` installed as the test's global allocator.

use std::fmt::Debug;

use clocked::laws::allocations;
use clocked::{Clock, Periodic, Runner};

use crate::{Behaviour, Canvas, Item, Look, Point, Rect, Scene, Time, Typeset, pure, typesetting};

/// Sampling is an applicative homomorphism, at any increasing ticks. `gaps` names the ticks: from tick 0, each gap
/// more. At each of them, a sample of `left` or `right` is what the same behaviour gives at that tick when every tick
/// is sampled, so it depends on its time alone; `left.map2(right, join)` samples as `join` of their samples; and
/// `pure` samples as its value.
pub fn sampling_commutes<C, A, B, O, F, G>(
    runner: impl Fn() -> Runner<C>,
    left: impl Fn() -> Behaviour<F>,
    right: impl Fn() -> Behaviour<G>,
    join: impl Fn(A, B) -> O + Copy,
    gaps: &[usize],
) where
    C: Periodic,
    A: Clone + PartialEq + Debug,
    B: Clone + PartialEq + Debug,
    O: PartialEq + Debug,
    F: Fn(Time<C>) -> A,
    G: Fn(Time<C>) -> B,
{
    let (every_left, every_right) = (left(), right());
    let every: Vec<(A, B)> = runner()
        .block(gaps.iter().sum())
        .into_iter()
        .map(|t| (every_left.sample(t), every_right.sample(t)))
        .collect();

    let mut ticks = runner();
    let (some_left, some_right) = (left(), right());
    let both = left().map2(right(), join);
    let mut at = 0;
    for &gap in gaps {
        at += gap;
        for t in ticks.block(gap).into_iter().skip(gap.saturating_sub(1)) {
            let (l, r) = every[at - 1].clone();
            let n = t.n();
            assert_eq!(some_left.sample(t), l, "left at tick {n}");
            assert_eq!(some_right.sample(t), r, "right at tick {n}");
            assert_eq!(pure(l.clone()).sample(t), l, "pure at tick {n}");
            assert_eq!(both.sample(t), join(l, r), "map2 at tick {n}");
        }
    }
}

/// What a canvas was asked to draw, in order, so that two paints can be compared.
#[derive(Clone, Debug, PartialEq)]
pub enum Stroke<L> {
    Fill(Look, Rect, f32, u32),
    Layer(Look, Point, L),
}

impl<L: Clone> Canvas<L> for Vec<Stroke<L>> {
    fn fill(&mut self, look: Look, rect: Rect, round: f32, rgba: u32) {
        self.push(Stroke::Fill(look, rect, round, rgba));
    }
    fn layer(&mut self, look: Look, at: Point, layer: &L) {
        self.push(Stroke::Layer(look, at, layer.clone()));
    }
}

/// A scene's meaning: each fill as it is, each layer typeset afresh from its content.
fn fresh<R, T: Typeset>(
    make: &impl Fn() -> T,
    scene: &Scene<R, T::Content>,
) -> Vec<Stroke<T::Layer>> {
    let mut strokes = Vec::new();
    scene.each_drawn(Look::PLAIN, &mut |look, item| match *item {
        Item::Fill {
            rect, round, rgba, ..
        } => strokes.push(Stroke::Fill(look, rect, round, rgba)),
        Item::Layer { at, content, .. } => {
            strokes.push(Stroke::Layer(look, at, make().typeset(content)));
        }
        Item::Group(_) => {}
    });
    strokes
}

/// An incremental paint equals a fresh paint, and a layer depends only on its content's hash. A memo with `S` slots
/// and `P` places draws `scenes` in turn, a frame each; after frame `n` its typesetter steps `pace(n)` times, so a
/// slow typesetter falls behind and a fast one keeps up. At each frame, each place shows the layer a fresh typesetter makes from the place's content, or,
/// while that layer is on its way, the layer it showed the frame before; a frame allocates nothing. Then the last
/// scene is drawn again, the typesetter stepping once a frame, until the memo has every layer it names, and its paint must equal the fresh paint, stroke for
/// stroke. The places are each drawn in every scene.
pub fn painting_is_fresh<A, B, T, R, const N: usize, const S: usize, const P: usize>(
    mut typing: Runner<A>,
    mut frames: Runner<B>,
    make: impl Fn() -> T,
    scenes: &[Scene<R, T::Content>],
    pace: impl Fn(usize) -> usize,
) where
    A: Clock,
    B: Clock,
    T: Typeset,
    T::Layer: Clone + PartialEq + Debug,
{
    let (mut typesetter, mut memo) = typesetting::<A, B, T, N, S, P>(make());
    let mut last: [Option<T::Layer>; P] = std::array::from_fn(|_| None);
    let mut typeset = |typesetter: &mut _, steps| {
        for _ in 0..steps {
            typing.step(typesetter, ());
        }
    };
    for (n, scene) in scenes.iter().enumerate() {
        for t in frames.block(1) {
            let ((), taken) = allocations(|| memo.frame(t, scene));
            assert_eq!(taken, 0, "frame {n} allocates");
        }
        scene.each_drawn(Look::PLAIN, &mut |_, item| {
            if let Item::Layer { place, content, .. } = *item {
                let shown = memo.shown(place).cloned();
                assert!(
                    shown.as_ref() == Some(&make().typeset(content)) || shown == last[place.0],
                    "frame {n}: {place:?} shows {shown:?}, neither its content's layer nor its last"
                );
                last[place.0] = shown;
            }
        });
        typeset(&mut typesetter, pace(n));
    }

    let Some(scene) = scenes.last() else { return };
    let want = fresh(&make, scene);
    for _ in 0..4 * (N + S) {
        for t in frames.block(1) {
            memo.frame(t, scene);
        }
        let mut got = Vec::new();
        scene.paint(&memo, &mut got);
        if got == want {
            return;
        }
        typeset(&mut typesetter, 1);
    }
    panic!("the memo never drew the last scene as a fresh paint does");
}
