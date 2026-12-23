//! The sizes at which a tree is drawn whole: every leaf, of a `Never` node those of its focused
//! child. A larger rectangle holds whatever a smaller one holds, so the smallest sizes say all.

use super::Tile;
use super::measures::Measures;
use super::node::{Axis, Fit};
use super::px::{Px, Rect, Size};
use super::tree::Tree;

/// None of these is as wide and as high as another.
pub(crate) struct Needs(Vec<Size>);

impl Needs {
    pub(crate) fn of<L: Tile>(tree: &Tree<L>, m: &Measures) -> Needs {
        match tree {
            Tree::Leaf(l) => {
                let (w, h) = l.shape().least(m.tall);
                Needs(vec![Size { w, h }])
            }
            Tree::Node(n) => match n.fit {
                Fit::Never => {
                    let focus = Needs::of(&n.focus.tree, m);
                    if n.len() > 1 {
                        focus.under_row(m)
                    } else {
                        focus
                    }
                }
                Fit::Fits => {
                    let kids: Vec<Needs> = n.parts().map(|p| Needs::of(&p.tree, m)).collect();
                    Needs::beside(&kids, n.axis, m).or(Needs::beside(&kids, n.axis.other(), m))
                }
            },
        }
    }

    /// The trees one after another on `axis`, a divider between each two.
    pub(crate) fn beside(kids: &[Needs], axis: Axis, m: &Measures) -> Needs {
        let none = Needs(vec![Size::default()]);
        kids.iter().enumerate().fold(none, |all, (i, kid)| {
            let gap = if i == 0 { Px(0) } else { m.divider };
            let pairs = all.0.iter().flat_map(|a| {
                kid.0.iter().map(move |b| match axis {
                    Axis::Across => Size {
                        w: a.w + gap + b.w,
                        h: a.h.max(b.h),
                    },
                    Axis::Down => Size {
                        w: a.w.max(b.w),
                        h: a.h + gap + b.h,
                    },
                })
            });
            Needs::smallest(pairs.collect())
        })
    }

    pub(crate) fn under_row(self, m: &Measures) -> Needs {
        let rows = self.0.into_iter().map(|s| Size {
            h: s.h + m.row,
            ..s
        });
        Needs(rows.collect())
    }

    fn or(mut self, other: Needs) -> Needs {
        self.0.extend(other.0);
        Needs::smallest(self.0)
    }

    fn smallest(mut sizes: Vec<Size>) -> Needs {
        sizes.sort_by_key(|s| (s.w, s.h));
        sizes.dedup_by(|next, kept| next.h >= kept.h);
        Needs(sizes)
    }

    pub(crate) fn fits(&self, rect: Rect) -> bool {
        self.0.iter().any(|s| s.w <= rect.w && s.h <= rect.h)
    }

    /// The least length along `axis` in a rectangle as long as `rect` across it; zero where no
    /// size is that short, which only a focused child alone meets.
    pub(crate) fn least(&self, axis: Axis, rect: Rect) -> Px {
        let across = axis.other();
        self.0
            .iter()
            .filter(|s| s.length(across) <= rect.length(across))
            .map(|s| s.length(axis))
            .min()
            .unwrap_or(Px(0))
    }
}
