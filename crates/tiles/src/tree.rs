//! Which window stands beside which: a binary tree with a line in each split.

use serde::{Deserialize, Serialize};

use super::place::Place;
use super::px::Side;

/// It names no axis: the picture finds that from the rectangle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Tree<W> {
    Window(W),
    Split(Box<Split<W>>),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Split<W> {
    pub first: Tree<W>,
    pub line: Line,
    pub second: Tree<W>,
}

/// It stands where the picture puts it, at a part of what it divides because of a drag, or at an
/// end. Which end is not said: the picture shows the side with the later window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Line {
    Free,
    Put(Place),
    End,
}

impl<W: Copy + Eq> Tree<W> {
    /// `one` and `two` on the two sides of a line, `two` on `side`.
    fn beside(one: Tree<W>, line: Line, two: Tree<W>, side: Side) -> Tree<W> {
        let (first, second) = match side {
            Side::First => (two, one),
            Side::Second => (one, two),
        };
        Tree::Split(Box::new(Split {
            first,
            line,
            second,
        }))
    }

    /// In order, the first side of each split before the second.
    pub(crate) fn leaves(&self) -> Vec<W> {
        match self {
            Tree::Window(w) => vec![*w],
            Tree::Split(s) => [s.first.leaves(), s.second.leaves()].concat(),
        }
    }

    /// The leaf at its end on `side`.
    pub(crate) fn end(&self, side: Side) -> W {
        match (self, side) {
            (Tree::Window(w), _) => *w,
            (Tree::Split(s), Side::First) => s.first.end(side),
            (Tree::Split(s), Side::Second) => s.second.end(side),
        }
    }

    pub(crate) fn least(&self) -> W
    where
        W: Ord,
    {
        match self {
            Tree::Window(w) => *w,
            Tree::Split(s) => s.first.least().min(s.second.least()),
        }
    }

    pub(crate) fn holds(&self, w: W) -> bool {
        match self {
            Tree::Window(own) => *own == w,
            Tree::Split(s) => s.first.holds(w) || s.second.holds(w),
        }
    }

    pub(crate) fn map<V>(&self, f: &impl Fn(W) -> V) -> Tree<V> {
        match self {
            Tree::Window(w) => Tree::Window(f(*w)),
            Tree::Split(s) => Tree::Split(Box::new(Split {
                first: s.first.map(f),
                line: s.line,
                second: s.second.map(f),
            })),
        }
    }

    /// `new` on `side` of the window `half`, which gives it a half of its place.
    pub(crate) fn halved(self, half: W, line: Line, new: W, side: Side) -> Tree<W> {
        match self {
            Tree::Window(w) if w == half => {
                Tree::beside(Tree::Window(w), line, Tree::Window(new), side)
            }
            Tree::Window(w) => Tree::Window(w),
            Tree::Split(s) => Tree::Split(Box::new(Split {
                first: s.first.halved(half, line, new, side),
                line: s.line,
                second: s.second.halved(half, line, new, side),
            })),
        }
    }

    /// Without the window `gone`, whose split goes with it; `None` where it was the only one.
    pub(crate) fn without(self, gone: W) -> Option<Tree<W>> {
        match self {
            Tree::Window(w) => (w != gone).then_some(Tree::Window(w)),
            Tree::Split(s) => {
                let Split {
                    first,
                    line,
                    second,
                } = *s;
                match (first.without(gone), second.without(gone)) {
                    (Some(first), Some(second)) => Some(Tree::Split(Box::new(Split {
                        first,
                        line,
                        second,
                    }))),
                    (one, two) => one.or(two),
                }
            }
        }
    }

    /// The split with `one` on its first side and `two` on its second.
    pub(crate) fn between(&mut self, one: W, two: W) -> Option<&mut Split<W>> {
        match self {
            Tree::Window(_) => None,
            Tree::Split(s) => match (s.first.holds(one), s.first.holds(two)) {
                (true, true) => s.first.between(one, two),
                (false, false) => s.second.between(one, two),
                (true, false) => s.second.holds(two).then_some(&mut **s),
                (false, true) => None,
            },
        }
    }

    /// Every split, each before those inside it.
    pub(crate) fn splits(&self) -> Vec<&Split<W>> {
        match self {
            Tree::Window(_) => Vec::new(),
            Tree::Split(s) => {
                let mut all = vec![&**s];
                all.extend(s.first.splits());
                all.extend(s.second.splits());
                all
            }
        }
    }
}
