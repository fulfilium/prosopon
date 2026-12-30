//! Where a new line opens, and where the lines stand of panes that were read without them.

use serde::{Deserialize, Serialize};

use super::home::application;
use super::leaf::Leaf;
use super::page::{Home, Page};
use super::panes::Axis;
use super::path::Path;
use super::place::{Place, Span};
use super::tree::{At, Fresh, Parts, Run, Tree};

/// Where the person last put a line between two kinds of page. It is read when a line between the
/// two is made, and never moves a line that stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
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
/// the shares of the pages after it.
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

/// The habits with `habit` in the place of the one between its two kinds.
fn put<K: Copy + Eq>(habits: &mut Vec<Habit<K>>, habit: Habit<K>) {
    let same =
        |h: &Habit<K>| (h.axis, h.before, h.after) == (habit.axis, habit.before, habit.after);
    match habits.iter_mut().find(|h| same(h)) {
        Some(h) => *h = habit,
        None => habits.push(habit),
    }
}

/// The habits once the person put the line named `at` where it stands in `tree`.
pub(crate) fn slid<P: Page>(
    habits: &mut Vec<Habit<P::Kind>>,
    tree: &Tree<Leaf<P>>,
    at @ (_, _, k): &At,
) {
    let runs = tree.runs();
    let Some(run) = runs.iter().find(|run| run.name(*k) == *at) else {
        return;
    };
    if let (Some(&(before, after)), Some(&place)) = (run.sides().get(*k), run.lines.get(*k)) {
        put(
            habits,
            Habit {
                axis: run.axis,
                before: before.page().kind(),
                after: after.page().kind(),
                place,
            },
        );
    }
}

/// A line that stands, or that stood on the desk an address was read on. A line between panes is
/// known by the applications on its two sides, and a line in a path by the pages.
struct Known<P> {
    before: P,
    after: P,
    at: Place,
}

fn known<P: Home>(run: &Run<'_, Leaf<P>>) -> Vec<Known<P>> {
    let sides: Vec<(P, P)> = match &run.parts {
        Parts::Pages(_) => {
            let page = |l: &Leaf<P>| l.page().clone();
            let sides = run.sides().into_iter();
            sides.map(|(a, b)| (page(a), page(b))).collect()
        }
        Parts::Panes(panes) => {
            let app = |path: &Path<Leaf<P>>| application(path.first().page());
            let two = panes.windows(2);
            two.map(|two| (app(two[0].last_path()), app(two[1].first_path())))
                .collect()
        }
    };
    let lines = run.lines.iter();
    sides
        .into_iter()
        .zip(lines)
        .map(|((before, after), &at)| Known { before, after, at })
        .collect()
}

/// `tree`, which `was` before, with every path that has other room than it had there opened anew: a
/// line of it that is inside the room stands, and the rest open (`places`).
pub(crate) fn settled<P: Home>(
    habits: &[Habit<P::Kind>],
    tree: Tree<Leaf<P>>,
    was: &Tree<Leaf<P>>,
) -> Tree<Leaf<P>> {
    let were = was.runs();
    tree.placed(&|run| match run.parts {
        Parts::Panes(_) => run.lines.clone(),
        Parts::Pages(path) => {
            let stood = |r: &Run<'_, Leaf<P>>| match r.parts {
                Parts::Panes(_) => false,
                Parts::Pages(p) => p.first().id() == path.first().id() && r.span == run.span,
            };
            if were.iter().any(stood) {
                run.lines.clone()
            } else {
                places(habits, run, &known(run))
            }
        }
    })
}

/// `read`, whose lines say nothing, with the lines of the desk it was read on, which had `panes` and
/// `left`. A row that stands where one with as many lines along the same axis stood has that row's.
/// In any other, and in a path, which has those of the path of its application, a line stands where
/// one stood between the same two, else after the same one, else before the same one (`places`).
pub(crate) fn lined<P: Home>(
    habits: &[Habit<P::Kind>],
    read: Tree<Leaf<P>>,
    panes: &Tree<Leaf<P>>,
    left: &[Path<Leaf<P>>],
) -> Tree<Leaf<P>> {
    let were = panes.runs();
    let left: Vec<Tree<Leaf<P>>> = left.iter().cloned().map(Tree::Path).collect();
    let kept: Vec<Run<'_, Leaf<P>>> = left.iter().flat_map(Tree::runs).collect();
    read.placed(&|run| match run.parts {
        Parts::Panes(_) => {
            let along =
                |r: &&Run<'_, Leaf<P>>| matches!(r.parts, Parts::Panes(_)) && r.axis == run.axis;
            let rows = || were.iter().filter(along);
            let there = rows().find(|r| r.steps == run.steps && r.lines.len() == run.lines.len());
            match there {
                Some(r) if r.lines.iter().all(|&at| run.span.clamp(at) == at) => r.lines.clone(),
                Some(_) | None => {
                    let were: Vec<Known<P>> = rows().flat_map(known).collect();
                    places(habits, run, &were)
                }
            }
        }
        Parts::Pages(path) => {
            let app = application(path.first().page());
            let same = |r: &&Run<'_, Leaf<P>>| match r.parts {
                Parts::Panes(_) => false,
                Parts::Pages(p) => application(p.first().page()) == app,
            };
            match were.iter().chain(&kept).find(same) {
                Some(r) if r.span == run.span && r.lines.len() == run.lines.len() => {
                    r.lines.clone()
                }
                Some(r) => places(habits, run, &known(r)),
                None => places(habits, run, &[]),
            }
        }
    })
}

/// Where the lines of `run` stand, given the lines there were, each of which is one of them at most:
/// first the lines between the same two, which stand unless they are outside the room, then those
/// after the same one, as where the one before it closed or came, then those before the same one, as
/// where the one after it was replaced: these leave room on both sides. Each is between the lines
/// beside it that are known. The rest open (`among`), each in the room left.
fn places<P: Home>(
    habits: &[Habit<P::Kind>],
    run: &Run<'_, Leaf<P>>,
    were: &[Known<P>],
) -> Vec<Place> {
    type Same<P> = fn(&Known<P>, &Known<P>) -> bool;
    type Inside = fn(Span, Place) -> bool;
    let wanted = known(run);
    let mut found: Vec<Option<Place>> = vec![None; wanted.len()];
    let mut free: Vec<&Known<P>> = were.iter().collect();
    let same: [(Same<P>, Inside); 3] = [
        (
            |a, b| a.before == b.before && a.after == b.after,
            |room, at| room.clamp(at) == at,
        ),
        (|a, b| a.after == b.after, Span::holds),
        (|a, b| a.before == b.before, Span::holds),
    ];
    for (is, inside) in same {
        for (k, want) in wanted.iter().enumerate() {
            if found[k].is_some() {
                continue;
            }
            let room = between(run.span, &found, k);
            let at = |w: &&Known<P>| is(want, w) && inside(room, w.at);
            if let Some(i) = free.iter().position(at) {
                found[k] = Some(free.remove(i).at);
            }
        }
    }
    let sides = run.sides();
    for k in 0..found.len() {
        if found[k].is_some() {
            continue;
        }
        let new = found[k..].iter().take_while(|p| p.is_none()).count();
        let line = Fresh {
            axis: run.axis,
            before: sides[k].0,
            after: sides[k].1,
            span: between(run.span, &found, k),
        };
        let later = sides[k..k + new].iter().map(|(_, after)| share(after));
        found[k] = Some(among(habits, &line, later.sum()));
    }
    found.into_iter().flatten().collect()
}

/// The room of line `k` between the nearest lines on its sides that are found.
fn between(span: Span, found: &[Option<Place>], k: usize) -> Span {
    Span {
        from: found[..k]
            .iter()
            .rev()
            .copied()
            .flatten()
            .next()
            .unwrap_or(span.from),
        to: found[k + 1..]
            .iter()
            .copied()
            .flatten()
            .next()
            .unwrap_or(span.to),
    }
}
