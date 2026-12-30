//! The laws of the lines: what moves when a person moves one, and what brings them back.

use std::collections::BTreeSet;

use proptest::prelude::*;
use tiles::{
    Act, Arranged, Axis, Divider, Id, Page, Pin, Place, Pull, Px, Rect, Tiles, Viewport, act,
    arrange, parse, print,
};

use super::check::{Along, Part, axis_of, drawn, given, least_of, lines, pages, rows, shape};
use super::laws::cases;
use super::page::{MEASURES, Pg};
use super::runs::{pull, run, states};

/// What a law that fails says of its state.
fn told(t: &Tiles<Pg>, at: Viewport, d: &Divider) -> String {
    let seen: Vec<_> = arrange(t, at, &MEASURES)
        .tiles
        .into_iter()
        .map(|p| (p.id, p.rect))
        .collect();
    format!("{} at {at:?}, {:?}, {d:?}, {seen:?}", print(t), lines(t))
}

type Picture = (Vec<(Id, Rect)>, Vec<(Id, Id, Rect)>);

/// Where each tile and each divider is drawn.
fn picture(a: &Arranged<Pg>) -> Picture {
    (
        a.tiles.iter().map(|t| (t.id, t.rect)).collect(),
        a.dividers
            .iter()
            .map(|d| (d.before, d.after, d.rect))
            .collect(),
    )
}

/// The same divider after an act.
fn again<'a>(a: &'a Arranged<Pg>, d: &Divider) -> Option<&'a Divider> {
    a.dividers
        .iter()
        .find(|e| (e.before, e.after) == (d.before, d.after))
}

/// Whether two rectangles have an edge of `d` between them and `r` is one of them.
fn touches(r: Rect, d: &Divider) -> bool {
    let along = |r: Rect| match d.axis {
        Axis::Across => (r.x.0, r.w.0),
        Axis::Down => (r.y.0, r.h.0),
    };
    let ((at, length), (from, gap)) = (along(r), along(d.rect));
    at + length == from || at == from + gap
}

fn leaves(part: Part<'_>) -> BTreeSet<Id> {
    part.leaves().iter().map(|l| l.id()).collect()
}

/// The leaves of the two panes the divider stands between, and the ones of them that are in a row
/// that is turned, the divider's own or one inside those: its panes are scaled.
fn beside(t: &Tiles<Pg>, a: &Arranged<Pg>, d: &Divider) -> (BTreeSet<Id>, BTreeSet<Id>) {
    let all = rows(t);
    let (row, _) = all
        .iter()
        .find(|(_, path)| *path == d.node)
        .expect("a divider's row");
    let two: BTreeSet<Id> = row
        .parts()
        .into_iter()
        .map(leaves)
        .filter(|ids| ids.contains(&d.before) || ids.contains(&d.after))
        .flatten()
        .collect();
    let lit = drawn(a);
    let turned = |row: Along<'_>| row.lit(&lit).len() > 1 && axis_of(a, row) != row.axis;
    let turned = all
        .iter()
        .filter(|(row, path)| path.starts_with(&d.node) && turned(*row))
        .flat_map(|(row, _)| leaves(Part::Row(*row)))
        .collect();
    (two, turned)
}

/// How each row is drawn: which of its panes, and along which axis.
fn layout(t: &Tiles<Pg>, a: &Arranged<Pg>) -> Vec<(Vec<usize>, Option<Axis>)> {
    let lit = drawn(a);
    rows(t)
        .into_iter()
        .map(|(row, _)| {
            let panes = row.lit(&lit);
            let axis = (panes.len() > 1).then(|| axis_of(a, row));
            (panes, axis)
        })
        .collect()
}

proptest! {
    #![proptest_config(cases(256))]

    /// A person who moves a line changes the two panes at it and no other: in the two, the tiles
    /// that touch the line, and the tiles of a turned row, whose places are parts of its pane. A
    /// pane that is given room may draw its rows another way, and more of them; no tile goes, or is
    /// under its least size.
    #[test]
    fn a_moved_line_changes_the_two_panes_at_it((home, m, first, steps) in run(), pull in pull()) {
        for (_, _, t, at) in states(home, first, &steps) {
            let a = arrange(&t, at, &m);
            for d in &a.dividers {
                let Some(slide) = d.pulled(pull) else { continue };
                let b = arrange(&act(t.clone(), slide), at, &m);
                let same = layout(&t, &a) == layout(&t, &b);
                let (two, turned) = beside(&t, &a, d);
                prop_assert!(drawn(&b).is_superset(&drawn(&a)));
                prop_assert!(drawn(&b).difference(&drawn(&a)).all(|id| two.contains(id)));
                for was in &a.tiles {
                    let now = b.tiles.iter().find(|p| p.id == was.id).expect("a drawn tile");
                    let may = two.contains(&was.id) && (!same || touches(was.rect, d) || turned.contains(&was.id));
                    prop_assert!(was.rect == now.rect || may, "{:?} became {:?}: {}", was.rect, now.rect, told(&t, at, d));
                    let (w, h) = least_of(&now.page, Px(0));
                    prop_assert!(u64::from(now.rect.w.0) >= w && u64::from(now.rect.h.0) >= h);
                }
                for was in a.dividers.iter().filter(|e| (e.before, e.after) != (d.before, d.after)) {
                    let inside = two.contains(&was.before) && two.contains(&was.after);
                    let stood = again(&b, was).is_some_and(|now| now.at == was.at);
                    prop_assert!(stood || (inside && (!same || turned.contains(&was.before))));
                }
            }
        }
    }

    /// A dragged line stands where it was left, within its range: on that pixel, or on a notch, or
    /// back where it was, no further from it than half the gap. In a turned row with more pixels
    /// than its pane has parts of the whole, on the nearest pixel that a part is drawn at. The
    /// range is what it was, unless a pane at the line now draws its rows another way.
    #[test]
    fn a_dragged_line_stands_where_it_was_left((home, m, first, steps) in run(), x in 0u32..2600) {
        for (_, _, t, at) in states(home, first, &steps) {
            let a = arrange(&t, at, &m);
            for d in &a.dividers {
                let asked = x.clamp(d.range.start.0, d.range.end.0);
                let left = match d.pulled(Pull::To(Px(x))) {
                    Some(slide) => {
                        let b = arrange(&act(t.clone(), slide), at, &m);
                        let e = again(&b, d).expect("the divider is still drawn");
                        if layout(&t, &a) == layout(&t, &b) {
                            prop_assert_eq!(&e.range, &d.range, "{}: {}", asked, told(&t, at, d));
                        }
                        prop_assert!(e.pulled::<Pg>(Pull::To(e.at)).is_none());
                        e.at.0
                    }
                    None => d.at.0,
                };
                let near = (m.divider.0 / 2).saturating_add(coarse(&t, &a, d));
                prop_assert!(left.abs_diff(asked) <= near, "{} for {}: {}", left, asked, told(&t, at, d));
            }
        }
    }

    /// Of two moves of one line the last counts, and two moves of two lines give one picture in
    /// either order, where each pull is the same act before the other and after it: a line that a
    /// least size holds off its place is written with the one that moves (`Act::Slide`).
    #[test]
    fn moves_of_lines_do_not_depend_on_their_order((home, m, first, steps) in run(), one in pull(), two in pull()) {
        for (_, _, t, at) in states(home, first, &steps) {
            let dividers = arrange(&t, at, &m).dividers;
            let taken = |t: &Tiles<Pg>, act: &Option<Act<Pg>>| match act {
                Some(a) => tiles::act(t.clone(), a.clone()),
                None => t.clone(),
            };
            // The person pulls the second line in the picture they see after the first.
            let pulled = |t: &Tiles<Pg>, d: &Divider, pull| {
                again(&arrange(t, at, &m), d).and_then(|d| d.pulled(pull))
            };
            for (i, d) in dividers.iter().enumerate() {
                let (p, q) = (d.pulled(one), d.pulled(two));
                // A line that is not drawn at its place, as one in a turned row, gives way to one
                // that passes it.
                let kept = |act| {
                    let mut lines = lines(&taken(&t, act));
                    lines.retain(|l| (l.0, l.1) != (d.before, d.after));
                    lines
                };
                if q.is_some() && kept(&p) == kept(&q) {
                    let last = arrange(&taken(&taken(&t, &p), &q), at, &m);
                    prop_assert_eq!(picture(&last), picture(&arrange(&taken(&t, &q), at, &m)), "{:?} {:?} {}", p, q, told(&t, at, d));
                }
                for e in &dividers[i + 1..] {
                    let q = e.pulled(two);
                    let (a, b) = (taken(&t, &p), taken(&t, &q));
                    let (then, before) = (pulled(&a, e, two), pulled(&b, d, one));
                    if (&then, &before) == (&q, &p) {
                        let (ab, ba) = (taken(&a, &then), taken(&b, &before));
                        prop_assert_eq!(picture(&arrange(&ab, at, &m)), picture(&arrange(&ba, at, &m)), "{} {:?}", told(&t, at, d), (e.before, e.after));
                    }
                }
            }
        }
    }

    /// The keys walk a line forward from notch to notch to the end of its range, and back to its
    /// start.
    #[test]
    fn the_keys_reach_both_ends_of_the_range((home, m, first, steps) in run()) {
        for (_, _, t, at) in states(home, first, &steps) {
            for d in arrange(&t, at, &m).dividers {
                for (key, last) in [(Pull::On, Pull::End), (Pull::Back, Pull::Start)] {
                    let (mut t, mut d) = (t.clone(), d.clone());
                    let mut taken = 0;
                    while let Some(slide) = d.pulled(key) {
                        t = act(t, slide);
                        let now = again(&arrange(&t, at, &m), &d).expect("still drawn").clone();
                        let further = if key == Pull::On { now.at > d.at } else { now.at < d.at };
                        prop_assert!(further, "{} to {}: {}", d.at.0, now.at.0, told(&t, at, &d));
                        d = now;
                        taken += 1;
                        prop_assert!(taken <= 6);
                    }
                    prop_assert!(d.pulled::<Pg>(last).is_none());
                }
            }
        }
    }

    /// A slide writes places alone, and twice is once.
    #[test]
    fn a_slide_writes_places_alone_and_twice_is_once((home, _m, first, steps) in run()) {
        for (was, made, now, _) in states(home, first, &steps) {
            if let Some(super::runs::Made::Act(slide @ Act::Slide { .. })) = made {
                prop_assert_eq!(shape(&now), shape(&was));
                prop_assert_eq!(&act(now.clone(), slide), &now);
            }
        }
    }

    /// A host may print its address without the docked page. The lines between the other pages
    /// stay where they are when that address is read, and the docked page's line comes back
    /// where the person put it.
    #[test]
    fn an_address_without_the_docked_page_moves_no_line((home, _m, first, steps) in run()) {
        for (_, _, t, _) in states(home, first, &steps) {
            let released = act(t.clone(), Act::Release);
            let read = parse(&print(&released), &t);
            prop_assert_eq!(pages(&read), pages(&released));
            let docked = t.root().iter().filter(|w| w.leaves().last().is_some_and(|l| l.page().pin() == Pin::Pinned)).count();
            let end = t.root().focus.leaves()[t.root().focus.leaves().len() - 1];
            // A page docked in two workspaces at once has two lines, and one of them is kept.
            if docked != 1 || end.page().pin() == Pin::Free || end.id() == t.focused().id() {
                continue;
            }
            // A line at the very end of its panes' room leaves one of them none, and is not kept.
            if !roomy(&t, end.id()) {
                continue;
            }
            for without in [released, read] {
                let again = act(without, Act::Hold(end.page().clone()));
                if shape(&again) == shape(&t) {
                    prop_assert_eq!(pages(&again), pages(&t));
                }
            }
        }
    }
}

/// Whether the line before the docked page `end` leaves it and the panes before it some room.
fn roomy(t: &Tiles<Pg>, end: Id) -> bool {
    let of = |tree| match Part::of(tree) {
        Part::Row(row) if row.axis == Axis::Across => Some(across(row)),
        Part::Row(_) | Part::Leaf(_) => None,
    };
    let docked = t
        .root()
        .iter()
        .find(|w| w.leaves().last().is_some_and(|l| l.id() == end));
    docked.and_then(of).is_some_and(|mut places| {
        let end = places.pop();
        end < Place::at(Place::PARTS) && places.into_iter().all(|p| Some(p) < end)
    })
}

/// The start and the places of every line across in `row`, its own last.
fn across(row: Along<'_>) -> Vec<Place> {
    let inside = row.parts().into_iter().flat_map(|part| match part {
        Part::Row(row) => across(row),
        Part::Leaf(_) => Vec::new(),
    });
    let own = (row.axis == Axis::Across).then(|| row.panes.lines());
    Place::at(0)
        .into_iter()
        .chain(inside)
        .chain(own.into_iter().flatten())
        .collect()
}

/// How far the pixel a line is asked for can be from the nearest one a part is drawn at: none
/// where the pane that its places are parts of has as many parts as pixels, and else half the
/// pixels of a part, and half a pixel.
fn coarse(t: &Tiles<Pg>, a: &Arranged<Pg>, d: &Divider) -> u32 {
    let all = rows(t);
    let find = |path: &[usize]| all.iter().find(|(_, p)| p == path).map(|(row, _)| *row);
    let row = find(&d.node).expect("a divider's row");
    let turned = |path: &[usize]| {
        find(path).is_some_and(|r| r.lit(&drawn(a)).len() > 1 && axis_of(a, r) != r.axis)
    };
    // The row itself where it is turned, else the pane of the nearest turned row around it.
    let deep = d.node.len();
    let scaled = if turned(&d.node) {
        deep
    } else {
        (1..deep)
            .rev()
            .find(|&k| turned(&d.node[..k]))
            .map_or(1, |k| k + 1)
    };
    let path = &d.node[..scaled];
    let part = Part::Row(find(path).expect("the row or one around it"));
    let rect = given(a, part, path).expect("it is drawn");
    let length = match d.axis {
        Axis::Across => rect.w.0,
        Axis::Down => rect.h.0,
    };
    let (mut from, mut to) = (0, Place::PARTS);
    for k in 1..scaled {
        let around = find(&path[..k]).expect("a row around it");
        if around.axis == row.axis {
            let lines: Vec<u16> = around.panes.lines().map(Place::parts).collect();
            let i = path[k];
            from = if i == 0 { from } else { lines[i - 1] };
            to = lines.get(i).copied().unwrap_or(to);
        }
    }
    match u32::from(to - from) {
        0 => u32::MAX,
        parts if length <= parts => 0,
        parts => length.div_ceil(2 * parts) + 1,
    }
}
