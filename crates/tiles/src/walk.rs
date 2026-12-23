//! Which leaves are drawn, and where. Each node takes the first of its arrangements whose
//! children are all drawn whole in its rectangle, and the last one when none does.

use super::Tile;
use super::apportion::apportion;
use super::measures::Measures;
use super::needs::{self, Needs};
use super::node::{Axis, Fit, Node, Part, Share};
use super::px::{Edge, Px, Rect, Viewport};
use super::tree::Tree;

pub(crate) struct Drawn<'t, L> {
    pub rect: Rect,
    pub of: Of<'t, L>,
}

pub(crate) enum Of<'t, L> {
    Leaf(&'t L),
    Split(Box<Split<'t, L>>),
}

/// A node as it is drawn: a run of its children from `first` on, along `axis`.
pub(crate) struct Split<'t, L> {
    pub node: &'t Node<L>,
    pub first: usize,
    pub axis: Axis,
    /// The crumb row, where the run leaves a child out.
    pub band: Option<Rect>,
    /// What the run and the dividers between it divide.
    pub body: Rect,
    pub kids: Kids<Kid<'t, L>>,
}

pub(crate) struct Kid<'t, L> {
    /// Its least length along the node's axis, at the length the node gives across it.
    pub least: Px,
    pub share: Share,
    pub drawn: Drawn<'t, L>,
}

/// One or more, in order.
pub(crate) struct Kids<T> {
    head: T,
    tail: Vec<T>,
}

#[derive(Debug, Clone, Copy)]
struct Arrangement {
    axis: Axis,
    first: usize,
    len: usize,
}

/// A node's arrangements but the last, which is the focused child alone: every run that holds
/// the focused child, the longer first; of one length, the node's own axis before the other, and
/// on each the runs that reach further after the focus first.
fn arrangements(axis: Axis, len: usize, focus: usize) -> impl Iterator<Item = Arrangement> {
    (2..=len).rev().flat_map(move |k| {
        [axis, axis.other()].into_iter().flat_map(move |axis| {
            (focus.saturating_sub(k - 1)..=focus.min(len - k))
                .rev()
                .map(move |first| Arrangement {
                    axis,
                    first,
                    len: k,
                })
        })
    })
}

pub(crate) fn walk<'t, L: Tile>(root: &'t Node<L>, at: Viewport, m: &Measures) -> Drawn<'t, L> {
    let rect = Rect {
        x: Px(0),
        y: Px(0),
        w: at.w,
        h: at.h,
    };
    node(root, rect, m.root_row.edge(at), Px(0), m)
}

fn tree<'t, L: Tile>(t: &'t Tree<L>, rect: Rect, floor: Px, m: &Measures) -> Drawn<'t, L> {
    match t {
        Tree::Leaf(l) => Drawn {
            rect,
            of: Of::Leaf(l),
        },
        Tree::Node(n) => node(n, rect, Edge::Top, floor, m),
    }
}

fn node<'t, L: Tile>(
    n: &'t Node<L>,
    rect: Rect,
    edge: Edge,
    floor: Px,
    m: &Measures,
) -> Drawn<'t, L> {
    let of = |floor| -> Vec<Needs> { n.parts().map(|p| Needs::of(&p.tree, floor, m)).collect() };
    let (side, stacked) = (of(floor), of(m.tall));
    let needs = |a: Arrangement| {
        if needs::under(a.axis, a.len, floor, m) == floor {
            &side
        } else {
            &stacked
        }
    };
    let alone = Arrangement {
        axis: n.axis,
        first: n.index(),
        len: 1,
    };
    let chosen = match n.fit {
        Fit::Never => alone,
        Fit::Fits => arrangements(n.axis, n.len(), n.index())
            .find(|&a| {
                let run = &needs(a)[a.first..a.first + a.len];
                let joined = Needs::beside(run, a.axis, m);
                let joined = if a.len < n.len() {
                    joined.under_row(m)
                } else {
                    joined
                };
                joined.fits(rect)
            })
            .unwrap_or(alone),
    };
    let Arrangement { axis, first, len } = chosen;
    let within = needs::under(axis, len, floor, m);
    let (band, body) = if len < n.len() {
        let (band, body) = rect.band(m.row, edge);
        (Some(band), body)
    } else {
        (None, rect)
    };
    let leasts: Vec<(Px, u32)> = n
        .parts()
        .skip(first)
        .zip(&needs(chosen)[first..first + len])
        .map(|(p, need)| (need.least(axis, body), u32::from(p.share.weight())))
        .collect();
    let (sizes, gaps) = lengths(body.length(axis), &leasts, m.divider);
    let lay = |j: usize, part: &'t Part<L>| {
        let before: Px = sizes[..j]
            .iter()
            .chain(&gaps[..j])
            .fold(Px(0), |a, &l| a + l);
        Kid {
            least: leasts[j].0,
            share: part.share,
            drawn: tree(&part.tree, body.cut(axis, before, sizes[j]), within, m),
        }
    };
    let focus = n.index() - first;
    let mut kids = Kids::one(lay(focus, &n.focus));
    for (j, part) in n.before[first..].iter().enumerate().rev() {
        kids.prepend(lay(j, part));
    }
    for (j, part) in n.after[..len - focus - 1].iter().enumerate() {
        kids.push(lay(focus + 1 + j, part));
    }
    Drawn {
        rect,
        of: Of::Split(Box::new(Split {
            node: n,
            first,
            axis,
            band,
            body,
            kids,
        })),
    }
}

/// The children's lengths, and the dividers' between them: all sum to `length`. Each divider is
/// `d` when the length holds them all, and the children get nothing otherwise.
pub(crate) fn lengths(length: Px, children: &[(Px, u32)], d: Px) -> (Vec<Px>, Vec<Px>) {
    let n = children.len().saturating_sub(1);
    let gaps: u64 = std::iter::repeat_n(u64::from(d.0), n).sum();
    if u64::from(length.0) >= gaps {
        (
            apportion(length - Px::saturating(gaps), children),
            vec![d; n],
        )
    } else {
        (
            vec![Px(0); children.len()],
            apportion(length, &vec![(Px(0), 1); n]),
        )
    }
}

impl<'t, L> Drawn<'t, L> {
    /// The drawn leaves, in order.
    pub(crate) fn leaves(&self) -> Vec<&'t L> {
        match &self.of {
            Of::Leaf(l) => vec![*l],
            Of::Split(s) => s.kids.iter().flat_map(|k| k.drawn.leaves()).collect(),
        }
    }
}

impl<T> Kids<T> {
    fn one(head: T) -> Kids<T> {
        Kids {
            head,
            tail: Vec::new(),
        }
    }

    fn push(&mut self, t: T) {
        self.tail.push(t);
    }

    fn prepend(&mut self, t: T) {
        let old = std::mem::replace(&mut self.head, t);
        self.tail.insert(0, old);
    }

    pub(crate) fn len(&self) -> usize {
        1 + self.tail.len()
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = &T> {
        std::iter::once(&self.head).chain(&self.tail)
    }

    pub(crate) fn first(&self) -> &T {
        &self.head
    }

    pub(crate) fn last(&self) -> &T {
        self.tail.last().unwrap_or(&self.head)
    }
}
