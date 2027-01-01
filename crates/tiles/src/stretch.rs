//! Which pages of a window are drawn, and where.

use std::ops::Range;

use super::act::Between;
use super::desktop::{Desktop, Habit};
use super::divider::{Divider, Divides, Drawn, Still};
use super::layout::has_room;
use super::measures::Measures;
use super::once::About;
use super::page::Home;
use super::picture::{Bar, Placed, bar, gaps};
use super::place::Place;
use super::px::{Axis, Px, Rect, Side};
use super::tree::Line;

/// The pages open in a window, from where it begins to the deepest, along the axis of its room.
pub(crate) struct Stretch<'d, P: Home> {
    pub desktop: &'d Desktop<P>,
    pub pages: Vec<P>,
    pub focus: usize,
    pub axis: Axis,
    pub m: &'d Measures,
}

/// Neighbouring pages of a stretch as they are drawn: page `first + i` has what is between
/// `edges[i]` and `edges[i + 1]`, less its part of the gaps. Each edge inside is a line. The outer
/// pages also give `bars`, one at each end behind which something waits, so no bar moves a line.
struct Run {
    first: usize,
    edges: Vec<Px>,
    bars: [Px; 2],
}

impl Run {
    fn count(&self) -> usize {
        self.edges.len() - 1
    }

    /// What page `i` of it has where every bar is drawn.
    fn page(&self, i: usize, gap: Px) -> Range<Px> {
        let (before, after) = gap.halves();
        let start = self.edges[i] + if i == 0 { self.bars[0] } else { after };
        let last = i + 1 == self.count();
        let end = self.edges[i + 1] - if last { self.bars[1] } else { before };
        start..end.max(start)
    }
}

impl<P: Home> Stretch<'_, P> {
    /// The pages that are drawn in `body` and the lines between and beside them. `bars` are the
    /// lines around the window that are at their ends; a page that waits at the same edge has the
    /// bar there, and is pulled first.
    pub(crate) fn drawn(
        &self,
        body: Rect,
        mut bars: Vec<Divider<P>>,
    ) -> (Vec<Placed<P>>, Vec<Divider<P>>) {
        let axis = self.axis;
        let around = [Side::First, Side::Second].map(|s| bars.iter().any(|b| b.is_at(axis, s)));
        let run = self.chosen(body, around);
        for side in [Side::First, Side::Second] {
            if let Some(own) = self.waits(&run, body, side, around) {
                bars.retain(|b| !b.is_at(axis, side));
                bars.push(own);
            }
        }
        let mut room = body;
        for (axis, side) in [
            (Axis::Down, Side::First),
            (Axis::Down, Side::Second),
            (Axis::Across, Side::First),
            (Axis::Across, Side::Second),
        ] {
            if let Some(bar) = bars.iter_mut().find(|b| b.is_at(axis, side)) {
                (bar.rect, room) = room.strip(axis, side, self.m.bar);
            }
        }
        // A page at an end where no bar is drawn has the room of it.
        let last = run.count() - 1;
        let placed = (0..=last).map(|i| {
            let page = &self.pages[run.first + i];
            let at = run.page(i, self.m.divider);
            let start = if i == 0 { room.start(axis) } else { at.start };
            let end = if i == last { room.end(axis) } else { at.end };
            let rect = room.part(axis, start, end);
            Placed {
                page: page.clone(),
                rect,
                fill: page.shape().fill(rect),
            }
        });
        let placed = placed.collect();
        bars.extend((1..=last).map(|i| self.line(&run, i, room)));
        (placed, bars)
    }

    /// The longest run that holds the focus and in which each line may stand; of two, the one that
    /// reaches further below the focus.
    fn chosen(&self, body: Rect, around: [bool; 2]) -> Run {
        let count = self.pages.len();
        let run = |first: usize, len: usize| {
            let bar = |waits: bool| if waits { self.m.bar } else { Px(0) };
            let pairs = (first..first + len - 1).map(|i| self.weights(i));
            let start = body.start(self.axis);
            let edges = edges(pairs, body.length(self.axis)).into_iter();
            Run {
                first,
                edges: edges.map(|x| start + x).collect(),
                bars: [
                    bar(first > 0 || around[0]),
                    bar(first + len < count || around[1]),
                ],
            }
        };
        let runs = (2..=count).rev().flat_map(|len| {
            let firsts = (self.focus + 1).saturating_sub(len)..=self.focus.min(count - len);
            firsts.rev().map(move |first| (first, len))
        });
        runs.map(|(first, len)| run(first, len))
            .find(|run| (1..run.count()).all(|i| self.stands(run, i)))
            .unwrap_or_else(|| run(self.focus, 1))
    }

    /// The line after page `i` of the stretch.
    fn between(&self, i: usize) -> Line {
        let habit = Habit {
            axis: self.axis,
            first: self.pages[i].kind(),
            second: self.pages[i + 1].kind(),
            line: Line::Free,
        };
        let mut habits = self.desktop.habits.iter();
        habits
            .find(|h| h.same(&habit))
            .map_or(Line::Free, |h| h.line)
    }

    fn weights(&self, i: usize) -> (u16, u16) {
        match self.between(i) {
            Line::Free => {
                let share = |i: usize| u16::from(self.pages[i].share().weight());
                (share(i), share(i + 1))
            }
            Line::Put(place) => (place.parts(), Place::PARTS - place.parts()),
            Line::End => (1, 1),
        }
    }

    /// Whether the line before page `i` of `run` may stand.
    fn stands(&self, run: &Run, i: usize) -> bool {
        let tight = self.m.tight.length(self.axis);
        let have = |least: &dyn Fn(usize) -> Px| {
            [i - 1, i].into_iter().all(|i| {
                let page = run.page(i, self.m.divider);
                // The parts of three pages are rounded one after another, which can take a pixel.
                page.end - page.start + Px(1) >= least(run.first + i)
            })
        };
        match self.between(run.first + i - 1) {
            Line::Free => have(&|i| tight.max(self.pages[i].shape().least(self.axis, self.m.tall))),
            Line::Put(_) => have(&|_| tight),
            Line::End => false,
        }
    }

    /// The bar of the page that waits next to `run` on `side`, where both it and the page beside it
    /// would have the smallest size with the line in the middle.
    fn waits(&self, run: &Run, body: Rect, side: Side, around: [bool; 2]) -> Option<Divider<P>> {
        let axis = self.axis;
        let last = run.count() - 1;
        let end = run.first + run.count();
        let bar_of = |stays: bool| if stays { self.m.bar } else { Px(0) };
        // Of the two pages the later one, what the line between them divides, and what the two have:
        // a bar stays where something more waits behind the one that comes.
        let (second, room, sides, line) = match side {
            Side::First => (
                run.first,
                run.edges[0]..run.edges[1],
                run.edges[0] + bar_of(run.first > 1 || around[0])..run.page(0, self.m.divider).end,
                1,
            ),
            Side::Second => (
                end,
                run.edges[last]..run.edges[last + 1],
                run.page(last, self.m.divider).start
                    ..run.edges[last + 1] - bar_of(end + 1 < self.pages.len() || around[1]),
                last,
            ),
        };
        if second == 0 || second == self.pages.len() {
            return None;
        }
        let middle = room.start + Place::HALF.along(room.end - room.start);
        let rect = body.part(axis, sides.start, sides.end);
        let tight = self.m.tight.length(axis);
        has_room(rect, axis, middle, self.m.divider, tight).then(|| {
            bar(Bar {
                axis,
                waits: side,
                line: self.name(second),
                room,
                sides,
                // The page beside the bar has all that the line divides.
                still: self.still(run, line, side, (1, 1)),
                m: self.m,
            })
        })
    }

    /// The line before page `i` of `run`, which is drawn in `rest`.
    fn line(&self, run: &Run, i: usize, rest: Rect) -> Divider<P> {
        let (axis, gaps) = (self.axis, gaps(self.m, self.axis));
        let (before, after) = gaps.divider.halves();
        let at = run.edges[i];
        let first = run.page(i - 1, gaps.divider).start + gaps.tight + before;
        let second = run.page(i, gaps.divider).end - gaps.tight - after;
        let own = self.weights(run.first + i - 1);
        let inside = [
            self.still(run, i - 1, Side::Second, (own.0, own.0 + own.1)),
            self.still(run, i + 1, Side::First, (own.1, own.0 + own.1)),
        ];
        Divider {
            rect: rest.part(axis, at - before, at + after),
            axis,
            line: self.name(run.first + i),
            drawn: Drawn::Between,
            at,
            range: first..second,
            room: run.edges[i - 1]..run.edges[i + 1],
            still: inside.concat(),
            gaps,
        }
    }

    /// The line at edge `i` of `run`, whose room ends at a line that moves; none at an end of it. The
    /// page between the two has `had.0` of the `had.1` parts of the moved line's room.
    fn still(&self, run: &Run, i: usize, moves: Side, had: (u16, u16)) -> Vec<Still<P>> {
        if i == 0 || i >= run.count() {
            return Vec::new();
        }
        vec![Still {
            line: self.name(run.first + i),
            at: run.edges[i],
            divides: Divides::Pages {
                parts: self.weights(run.first + i - 1),
                had,
            },
            moves,
        }]
    }

    /// The line before page `i` of the stretch.
    fn name(&self, i: usize) -> Between<P> {
        Between::Pages {
            axis: self.axis,
            first: self.pages[i - 1].clone(),
            second: self.pages[i].clone(),
        }
    }
}

/// `len` divided so that each two neighbours have the parts that their pair says: where each part
/// begins, and where the last ends.
fn edges(pairs: impl Iterator<Item = (u16, u16)>, len: Px) -> Vec<Px> {
    let mut parts: Vec<u128> = vec![1];
    let mut last = 1;
    for (first, second) in pairs {
        for part in &mut parts {
            *part *= u128::from(first);
        }
        last *= u128::from(second);
        parts.push(last);
        // Many pages would pass a `u128`; what is lost here is far under a pixel.
        while parts.iter().any(|part| *part >> 64 > 0) {
            for part in &mut parts {
                *part = (*part >> 8).max(1);
            }
            last = (last >> 8).max(1);
        }
    }
    let whole: u128 = parts.iter().sum();
    let mut sum = 0;
    let ends = parts.iter().map(|part| {
        sum += part;
        Px::saturating((sum * u128::from(len.0) + whole / 2) / whole)
    });
    std::iter::once(Px(0)).chain(ends).collect()
}
