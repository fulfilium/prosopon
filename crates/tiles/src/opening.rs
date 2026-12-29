//! Where a new line opens, and where the lines stand of a tree that was read without them.

use super::Tiles;
use super::leaf::Leaf;
use super::page::{Page, Pin};
use super::panes::Axis;
use super::place::{Place, Span};
use super::tree::{Bare, Fresh, Line, Tree};

/// Where the person last put a line between two kinds of page. It is read when a line between the
/// two is made, and never moves a line that stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Habit<K> {
    /// The axis the line's row runs along: a place across says nothing about one down.
    pub axis: Axis,
    pub before: K,
    pub after: K,
    pub place: Place,
}

/// A new line opens where the person last put one between these two kinds, where that is inside
/// the pane it divides; else it gives the two pages that pane in proportion to their shares.
pub(crate) fn opening<P: Page>(habits: &[Habit<P::Kind>], line: &Fresh<'_, Leaf<P>>) -> Place {
    among(habits, line, share(line.after))
}

/// `opening` of a line that has more new lines after it in the same span: `later` is the sum of
/// the shares of the panes after it.
fn among<P: Page>(habits: &[Habit<P::Kind>], line: &Fresh<'_, Leaf<P>>, later: u32) -> Place {
    let (before, after) = (line.before.page().kind(), line.after.page().kind());
    habits
        .iter()
        .find(|h| (h.axis, h.before, h.after) == (line.axis, before, after))
        .map(|h| h.place)
        .filter(|&at| line.span.holds(at))
        .unwrap_or_else(|| {
            let share = share(line.before);
            line.span.divided(share, share + later)
        })
}

fn share<P: Page>(leaf: &Leaf<P>) -> u32 {
    u32::from(leaf.page().share().weight())
}

/// The habits once a line between the two kinds of `line` was put at `place`.
fn put<P: Page>(habits: &mut Vec<Habit<P::Kind>>, line: &Fresh<'_, Leaf<P>>, place: Place) {
    let habit = Habit {
        axis: line.axis,
        before: line.before.page().kind(),
        after: line.after.page().kind(),
        place,
    };
    let same =
        |h: &Habit<P::Kind>| (h.axis, h.before, h.after) == (habit.axis, habit.before, habit.after);
    match habits.iter_mut().find(|h| same(h)) {
        Some(h) => *h = habit,
        None => habits.push(habit),
    }
}

/// The habits once the person put the line after pane `after` of the row at `row` where it stands
/// in `tree`.
pub(crate) fn slid<P: Page>(
    habits: &mut Vec<Habit<P::Kind>>,
    tree: &Tree<Leaf<P>>,
    row: &[usize],
    after: usize,
) {
    let lines = tree.lines();
    if let Some(line) = lines.iter().find(|l| l.row == row && l.after == after) {
        put(habits, &line.fresh, line.at);
    }
}

/// The tree without its end leaf, which is a pinned one that goes and comes back: where its line
/// stands is kept as a habit, unless the line would open there anyway. The focus stays, but passes
/// to the pane before where the end leaf had it. A tree of one leaf stays.
pub(crate) fn undocked<P: Page>(
    habits: &mut Vec<Habit<P::Kind>>,
    tree: Tree<Leaf<P>>,
) -> Tree<Leaf<P>> {
    let id = tree.end().id();
    let Some(path) = tree.path(&|l| l.id() == id) else {
        return tree;
    };
    if let Some(line) = tree.lines().iter().find(|l| l.fresh.after.id() == id)
        && opening(habits, &line.fresh) != line.at
    {
        put(habits, &line.fresh, line.at);
    }
    tree.remove(&path).0
}

/// The tiles `read`, whose lines say nothing, with the lines of `present`. A workspace that `read`
/// has without the pinned end that `present` has there is given the lines `present` has without
/// it, and where the pinned end's own line stood is kept, as `Act::Release` keeps it.
pub(crate) fn lined<P: Page>(read: Tiles<P>, present: &Tiles<P>) -> Tiles<P> {
    let pinned = |t: &Tree<Leaf<P>>| t.end().page().pin() == Pin::Pinned;
    let Tiles {
        root, mut habits, ..
    } = read;
    let mut were = present.root.iter();
    let root = root.map(|_, tree| {
        let Some(was) = were.next() else { return tree };
        if pinned(was) && !pinned(&tree) {
            let was = undocked(&mut habits, was.clone());
            tree.placed(&|row| places(&habits, row, &was.lines()))
        } else {
            tree.placed(&|row| places(&habits, row, &was.lines()))
        }
    });
    Tiles {
        root,
        habits,
        ..read
    }
}

/// Where the lines of `row` stand, given the lines there were. A row that stands where one with as
/// many lines along the same axis stood has that row's. In any other, a line has the place of one
/// that stood after the same page, else before the same page, where that is inside the row and past
/// the line before it; the rest open (`opening`), each in the room between those.
fn places<P: Page>(
    habits: &[Habit<P::Kind>],
    row: &Bare<'_, Leaf<P>>,
    were: &[Line<'_, Leaf<P>>],
) -> Vec<Place> {
    let along: Vec<&Line<'_, Leaf<P>>> = were.iter().filter(|l| l.fresh.axis == row.axis).collect();
    let there: Vec<Place> = along
        .iter()
        .filter(|l| l.row == row.path)
        .map(|l| l.at)
        .collect();
    let inside = there.iter().all(|&p| row.span.clamp(p) == p);
    if there.len() + 1 == row.panes.len() && inside {
        return there;
    }
    let mut from = row.span.from;
    let known: Vec<Option<Place>> = row
        .panes
        .windows(2)
        .map(|two| {
            let (before, after) = (two[0].last().page(), two[1].first().page());
            let room = Span {
                from,
                to: row.span.to,
            };
            let stood = |is: &dyn Fn(&Line<'_, Leaf<P>>) -> bool| {
                along
                    .iter()
                    .find(|l| is(l) && room.holds(l.at))
                    .map(|l| l.at)
            };
            let at = stood(&|l| l.fresh.before.page() == before && l.fresh.after.page() == after)
                .or_else(|| stood(&|l| l.fresh.before.page() == before))
                .or_else(|| stood(&|l| l.fresh.after.page() == after));
            from = at.unwrap_or(from);
            at
        })
        .collect();
    let mut from = row.span.from;
    (0..known.len())
        .map(|k| {
            let opens = || {
                let run = known[k..].iter().take_while(|p| p.is_none()).count();
                let to = known.get(k + run).copied().flatten();
                let line = Fresh {
                    axis: row.axis,
                    before: row.panes[k].last(),
                    after: row.panes[k + 1].first(),
                    span: Span {
                        from,
                        to: to.unwrap_or(row.span.to),
                    },
                };
                let later = row.panes[k + 1..=k + run].iter();
                among(habits, &line, later.map(|p| share(p.first())).sum())
            };
            from = known[k].unwrap_or_else(opens);
            from
        })
        .collect()
}
