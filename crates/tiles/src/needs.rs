//! The sizes at which a pane is drawn whole: every pane in it, and in each the page in focus. A
//! larger rectangle holds whatever a smaller one holds, so the smallest sizes say all.

use super::Tile;
use super::measures::Measures;
use super::panes::{Axis, Pane};
use super::path::Path;
use super::px::{Px, Rect, Size};

/// The least height of the flowing pages in `len` panes on `axis`, under `floor`: a page in a
/// stack is at least `Measures::tall` high. Pages side by side ask no height of their own, since
/// leaving one out would give no page more.
pub(crate) fn under(axis: Axis, len: usize, floor: Px, m: &Measures) -> Px {
    match axis {
        Axis::Down if len > 1 => m.tall,
        Axis::Down | Axis::Across => floor,
    }
}

/// Whose crumb row names the pages of a pane that are not drawn: one of its own, which takes
/// `Measures::row` of its height, or the row's around it, where that draws this pane alone.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Crumbs {
    Own,
    Given,
}

/// None of these is as wide and as high as another.
#[derive(Clone)]
pub(crate) struct Needs(Vec<Size>);

impl Needs {
    pub(crate) fn page<L: Tile>(page: &L, floor: Px) -> Needs {
        let (w, h) = page.shape().least(floor);
        Needs(vec![Size { w, h }])
    }

    /// Of a pane whose row, if it is one, runs along `own`. `floor` is the least height of the
    /// pane's flowing pages where no row of it stacks them.
    pub(crate) fn of<L: Tile>(
        pane: &Pane<L>,
        own: Axis,
        floor: Px,
        crumbs: Crumbs,
        m: &Measures,
    ) -> Needs {
        match pane {
            Pane::Path(Path::One(leaf)) => Needs::page(leaf, floor),
            Pane::Path(Path::Row(pages)) => Needs::page(&pages.focus, floor).under(crumbs, m),
            Pane::Cross(row) => {
                let joined = |axis| {
                    let floor = under(axis, row.len(), floor, m);
                    let panes = row.panes();
                    let each: Vec<Needs> = panes
                        .map(|p| Needs::of(p, own.other(), floor, Crumbs::Own, m))
                        .collect();
                    Needs::beside(&each, axis, m)
                };
                joined(own).or(joined(own.other()))
            }
        }
    }

    /// The panes one after another on `axis`, a divider between each two.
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

    /// With the height of the crumb row, where it is the pane's own.
    pub(crate) fn under(self, crumbs: Crumbs, m: &Measures) -> Needs {
        let row = match crumbs {
            Crumbs::Own => m.row,
            Crumbs::Given => Px(0),
        };
        let rows = self.0.into_iter().map(|s| Size { h: s.h + row, ..s });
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
    /// size is that short, which only a focused pane alone meets.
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
