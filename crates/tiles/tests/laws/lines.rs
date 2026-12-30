//! The laws of the lines: what moves when a person moves one, and what brings them back.

use std::collections::BTreeSet;

use proptest::prelude::*;
use tiles::{
    Act, Arranged, Axis, Desk, Divider, Id, Leaf, Place, Pull, Px, Rect, Viewport, act, arrange,
    print,
};

use super::check::{Along, Of, Part, axis_of, drawn, given, least_of, lines, rows, shape};
use super::laws::cases;
use super::page::{MEASURES, Pg};
use super::runs::{pull, run, states};

/// What a law that fails says of its state.
fn told(t: &Desk<Pg>, at: Viewport, d: &Divider) -> String {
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

/// Whether no edge of two rectangles is further than `off` pixels from the other's.
fn near(a: Rect, b: Rect, off: u32) -> bool {
    let edges = |r: Rect| [r.x.0, r.y.0, r.x.0 + r.w.0, r.y.0 + r.h.0];
    let edges = edges(a).into_iter().zip(edges(b));
    edges.into_iter().all(|(a, b)| a.abs_diff(b) <= off)
}

/// Whether the tile `r` stands at `d`, or under a crumb row that does.
fn touches(a: &Arranged<Pg>, r: Rect, d: &Divider) -> bool {
    let along = |r: Rect| match d.axis {
        Axis::Across => (r.x.0, r.w.0),
        Axis::Down => (r.y.0, r.h.0),
    };
    let ((at, length), (from, gap)) = (along(r), along(d.rect));
    let after = from + gap;
    let rows = a.rows.iter().map(|row| row.rect);
    let mut rows = rows.filter(|row| d.axis == Axis::Down && row.y.0 == after);
    at + length == from || at == after || rows.any(|row| at == row.y.0 + row.h.0)
}

fn leaves(part: Part<'_>) -> BTreeSet<Id> {
    part.leaves().iter().map(|l| l.id()).collect()
}

/// The leaves of the two panes the divider stands between, and the ones of them that are in a row
/// that is turned, the divider's own or one inside those: its panes are scaled.
fn beside(t: &Desk<Pg>, a: &Arranged<Pg>, d: &Divider) -> (BTreeSet<Id>, BTreeSet<Id>) {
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
fn layout(t: &Desk<Pg>, a: &Arranged<Pg>) -> Vec<(Vec<usize>, Option<Axis>)> {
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
    /// pane that is given room may draw its rows another way, and more pages of its paths; no pane
    /// goes, no path draws fewer pages unless it or a row around it is turned, and no tile is under its
    /// least size. A line that a least size held
    /// off its place is written where it is drawn, which is the nearest pixel a part is drawn at.
    #[test]
    fn a_moved_line_changes_the_two_panes_at_it((start, m, first, steps) in run(), pull in pull()) {
        for (_, _, t, at) in states(&start, first, &steps) {
            let a = arrange(&t, at, &m);
            for d in &a.dividers {
                let Some(slide) = d.pulled(pull) else { continue };
                let b = arrange(&act(t.clone(), slide), at, &m);
                let same = layout(&t, &a) == layout(&t, &b);
                let (two, turned) = beside(&t, &a, d);
                let off = coarse(&t, &a, d);
                let turns = rows(&t).into_iter().any(|(row, _)| {
                    matches!(row.of, Of::Panes(_)) && axis_of(&a, row) != axis_of(&b, row)
                });
                for path in t.panes().paths() {
                    let ids: BTreeSet<Id> = path.pages().into_iter().map(Leaf::id).collect();
                    let of = |a| drawn(a).intersection(&ids).count();
                    prop_assert!(of(&b) >= of(&a) || turns || !ids.is_disjoint(&turned), "{:?} {}", drawn(&b), told(&t, at, d));
                }
                prop_assert!(drawn(&b).difference(&drawn(&a)).all(|id| two.contains(id)));
                for was in &a.tiles {
                    let Some(now) = b.tiles.iter().find(|p| p.id == was.id) else {
                        prop_assert!(two.contains(&was.id) && !same);
                        continue;
                    };
                    let may = two.contains(&was.id) && (!same || touches(&a, was.rect, d) || turned.contains(&was.id));
                    prop_assert!(near(was.rect, now.rect, off) || may, "{:?} became {:?}: {}", was.rect, now.rect, told(&t, at, d));
                    let (w, h) = least_of(&now.page, Px(0));
                    prop_assert!(u64::from(now.rect.w.0) >= w && u64::from(now.rect.h.0) >= h);
                }
                for was in a.dividers.iter().filter(|e| (e.before, e.after) != (d.before, d.after)) {
                    let inside = two.contains(&was.before) && two.contains(&was.after);
                    let stood = again(&b, was).is_some_and(|now| now.at.0.abs_diff(was.at.0) <= off);
                    prop_assert!(stood || (inside && (!same || turned.contains(&was.before))));
                }
            }
        }
    }

    /// A dragged line stands where it was left, within its range: on that pixel, or on a notch, or
    /// back where it was, no further from it than half the gap. In a turned row with more pixels
    /// than its pane has parts of the whole, on the nearest pixel that a part is drawn at. The
    /// range is what it was, to that nearest pixel, unless a pane at the line now draws its rows
    /// another way.
    #[test]
    fn a_dragged_line_stands_where_it_was_left((start, m, first, steps) in run(), x in 0u32..2600) {
        for (_, _, t, at) in states(&start, first, &steps) {
            let a = arrange(&t, at, &m);
            for d in &a.dividers {
                let asked = x.clamp(d.range.start.0, d.range.end.0);
                let left = match d.pulled(Pull::To(Px(x))) {
                    Some(slide) => {
                        let b = arrange(&act(t.clone(), slide), at, &m);
                        let e = again(&b, d).expect("the divider is still drawn");
                        if layout(&t, &a) == layout(&t, &b) {
                            let off = |a: Px, b: Px| a.0.abs_diff(b.0);
                            let most = off(e.range.start, d.range.start).max(off(e.range.end, d.range.end));
                            prop_assert!(most <= coarse(&t, &a, d), "{}: {}", asked, told(&t, at, d));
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
    fn moves_of_lines_do_not_depend_on_their_order((start, m, first, steps) in run(), one in pull(), two in pull()) {
        for (_, _, t, at) in states(&start, first, &steps) {
            let dividers = arrange(&t, at, &m).dividers;
            let taken = |t: &Desk<Pg>, act: &Option<Act<Pg>>| match act {
                Some(a) => tiles::act(t.clone(), a.clone()),
                None => t.clone(),
            };
            // The person pulls the second line in the picture they see after the first.
            let pulled = |t: &Desk<Pg>, d: &Divider, pull| {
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
    fn the_keys_reach_both_ends_of_the_range((start, m, first, steps) in run()) {
        for (_, _, t, at) in states(&start, first, &steps) {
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
                        prop_assert!(taken <= 6, "{}", told(&t, at, &d));
                    }
                    prop_assert!(d.pulled::<Pg>(last).is_none());
                }
            }
        }
    }

    /// A slide writes places alone, and twice is once.
    #[test]
    fn a_slide_writes_places_alone_and_twice_is_once((start, _m, first, steps) in run()) {
        for (was, made, now, _) in states(&start, first, &steps) {
            if let Some(slide @ Act::Slide { .. }) = made {
                prop_assert_eq!(shape(&now), shape(&was));
                prop_assert_eq!(&act(now.clone(), slide), &now);
            }
        }
    }
}

/// How far the pixel a line is asked for can be from the nearest one a part is drawn at: none
/// where the pane that its places are parts of has as many parts as pixels, and else half the
/// pixels of a part, and half a pixel.
fn coarse(t: &Desk<Pg>, a: &Arranged<Pg>, d: &Divider) -> u32 {
    let scale = scale(t, a, &d.node);
    let parts = u32::from(scale.to - scale.from);
    match parts {
        0 => u32::MAX,
        // The parts are read off the pixels a line is drawn at, so they are one out at each end.
        parts if scale.length + 2 <= parts => 0,
        parts => scale.length.div_ceil(2 * parts) + 1,
    }
}

/// The places, in parts, that the lines of a row are drawn between, and the pixels they take.
struct Drawn {
    from: u16,
    to: u16,
    start: u32,
    length: u32,
}

impl Drawn {
    fn place(&self, at: Px) -> u16 {
        let parts = u32::from(self.to - self.from);
        let along = at.0.saturating_sub(self.start) * parts / self.length.max(1);
        self.from + u16::try_from(along).expect("no more than its parts")
    }
}

/// That of the row at `node`: of its own pane where it is turned, else of the pane of the nearest
/// turned row around it, else of the whole. A pane is between the lines at it as they are drawn.
fn scale(t: &Desk<Pg>, a: &Arranged<Pg>, node: &[usize]) -> Drawn {
    let all = rows(t);
    let find = |path: &[usize]| {
        let row = all.iter().find(|(_, p)| p == path).map(|(row, _)| *row);
        row.expect("the row or one around it")
    };
    let row = find(node);
    let on = axis_of(a, row);
    let turned = |path: &[usize]| {
        let r = find(path);
        r.lit(&drawn(a)).len() > 1 && axis_of(a, r) != r.axis
    };
    let deep = node.len();
    let scaled = if turned(node) {
        deep
    } else {
        let around = (0..deep).rev().find(|&k| turned(&node[..k]));
        around.map_or(0, |k| k + 1)
    };
    let path = &node[..scaled];
    let rect = given(a, Part::Row(find(path)), path).expect("it is drawn");
    let (start, length) = match on {
        Axis::Across => (rect.x.0, rect.w.0),
        Axis::Down => (rect.y.0, rect.h.0),
    };
    let (mut from, mut to) = (0, Place::PARTS);
    for k in (0..scaled).filter(|&k| find(&path[..k]).axis == row.axis) {
        let around = scale(t, a, &path[..k]);
        let lit = find(&path[..k]).lit(&drawn(a));
        let lines = a.dividers.iter().filter(|e| e.node == path[..k]);
        let lines: Vec<u16> = lines.map(|e| around.place(e.at)).collect();
        let i = lit.iter().position(|&i| i == path[k]).expect("it is drawn");
        from = i.checked_sub(1).map_or(from, |i| lines[i]);
        to = lines.get(i).copied().unwrap_or(to);
    }
    Drawn {
        from,
        to,
        start,
        length,
    }
}
