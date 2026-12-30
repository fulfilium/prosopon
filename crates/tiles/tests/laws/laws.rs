//! The laws of the layout, each over runs of acts, measures and viewports on generated trees of
//! any shape.

use std::cell::Cell;

use proptest::prelude::*;
use proptest::test_runner::{FileFailurePersistence, TestRunner};
use tiles::{
    Act, Address, Axis, Beside, Desk, Entry, Home, Id, Leaf, Measures, Page, Path, Place, Policy,
    Px, Saved, Shape, Stands, Viewport, act, arrange, entry, load, open, parse, print, stands,
};

use super::check::{
    Along, Of, Part, axis_of, beside, covers, drawn, floor_at, given, inside, least_of,
    nothing_between, other, pages, pieces, region, rows, screen, shape,
};
use super::page::Pg;
use super::runs::{
    Sketch, bare, bound, desk, ids, measures, page, policy, run, start, states, viewport,
};

/// The count a law over runs affords in the suite; `PROPTEST_CASES` raises it for one run. A
/// failing seed is kept beside this file.
pub(super) fn cases(n: u32) -> ProptestConfig {
    let n = std::env::var("PROPTEST_CASES")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(n);
    ProptestConfig {
        failure_persistence: Some(Box::new(FileFailurePersistence::WithSource(
            "proptest-regressions",
        ))),
        ..ProptestConfig::with_cases(n)
    }
}

/// Each page on a pane or kept, by its id: the application of its path, and the page.
fn named(desk: &Desk<Pg>) -> Vec<(Id, (Pg, Pg))> {
    let paths = desk.panes().paths().into_iter().chain(desk.left());
    let each = paths.flat_map(|path| {
        let app = application(path.first().page());
        let leaf = move |l: &Leaf<Pg>| (l.id(), (app.clone(), l.page().clone()));
        path.pages().into_iter().map(leaf)
    });
    each.collect()
}

proptest! {
    #![proptest_config(cases(256))]

    /// The tiles, the dividers and the rows cover the viewport exactly, with no overlap, and each
    /// drawn leaf is drawn once; a paged leaf's page stands inside its tile.
    #[test]
    fn arrange_covers_the_viewport_exactly((start, m, first, steps) in run()) {
        for (_, _, t, at) in states(&start, first, &steps) {
            let a = arrange(&t, at, &m);
            prop_assert_eq!(covers(&pieces(&a), screen(at)), Ok(()));
            prop_assert_eq!(drawn(&a).len(), a.tiles.len());
            for p in &a.tiles {
                prop_assert!(inside(p.fill, p.rect));
            }
        }
    }

    /// Every tile carries the page of its leaf. A crumb carries it too, or the application of the
    /// pane that page has the focus of.
    #[test]
    fn every_tile_and_crumb_is_named_by_what_it_leads_to((start, m, first, steps) in run()) {
        for (_, _, t, at) in states(&start, first, &steps) {
            let a = arrange(&t, at, &m);
            for p in &a.tiles {
                prop_assert_eq!(t.page(p.id), Some(&p.page));
            }
            for c in a.rows.iter().flat_map(|r| r.shown.iter().chain(&r.more)) {
                let paths = t.panes().paths();
                let path = paths.iter().find(|p| p.focused().id() == c.to);
                let app = path.map(|p| application(p.first().page()));
                prop_assert!(t.page(c.to) == Some(&c.page) || app.as_ref() == Some(&c.page));
            }
        }
    }

    /// The drawn region is a rectangle, and between two drawn panes, or two drawn pages of a path,
    /// stands none that is behind.
    #[test]
    fn the_drawn_region_is_a_rectangle_with_nothing_behind_between((start, m, first, steps) in run()) {
        for (_, _, t, at) in states(&start, first, &steps) {
            let a = arrange(&t, at, &m);
            prop_assert_eq!(region(&a), Ok(()));
            for (row, _) in rows(&t) {
                prop_assert_eq!(nothing_between(row, &a), Ok(()));
            }
        }
    }

    /// The focused leaf is drawn on every viewport.
    #[test]
    fn the_focused_leaf_is_drawn((start, m, first, steps) in run(), more in prop::collection::vec(viewport(), 1..4)) {
        for (_, _, t, at) in states(&start, first, &steps) {
            for v in more.iter().chain([&at]) {
                prop_assert!(drawn(&arrange(&t, *v, &m)).contains(&t.focused().id()));
            }
        }
    }

    /// Focusing any leaf, then arranging, draws it.
    #[test]
    fn every_leaf_is_reachable((start, m, first, steps) in run()) {
        for (_, _, t, at) in states(&start, first, &steps) {
            for id in ids(&t) {
                let focused = act(t.clone(), Act::Focus(id));
                prop_assert!(drawn(&arrange(&focused, at, &m)).contains(&id));
            }
        }
    }

    /// Every drawn tile is at least its page's least width and height, but a focused leaf drawn
    /// alone, which takes what the viewport gives.
    #[test]
    fn every_drawn_tile_has_its_least_size_but_a_focused_leaf_alone((start, m, first, steps) in run()) {
        for (_, _, t, at) in states(&start, first, &steps) {
            let a = arrange(&t, at, &m);
            if a.tiles.len() == 1 {
                continue;
            }
            for p in &a.tiles {
                let (w, h) = least_of(&p.page, Px(0));
                prop_assert!(u64::from(p.rect.w.0) >= w && u64::from(p.rect.h.0) >= h, "{:?} under {}x{}", p.rect, w, h);
            }
        }
    }

    /// Every drawn flowing page under a row whose panes are stacked is at least `tall` high.
    #[test]
    fn every_stacked_child_is_at_least_tall((start, m, first, steps) in run()) {
        for (_, _, t, at) in states(&start, first, &steps) {
            let a = arrange(&t, at, &m);
            let lit = drawn(&a);
            for (row, _) in rows(&t) {
                let kids = row.lit(&lit);
                if kids.len() < 2 || axis_of(&a, row) != Axis::Down {
                    continue;
                }
                let parts = row.parts();
                for l in kids.iter().flat_map(|&i| parts[i].leaves()) {
                    for p in a.tiles.iter().filter(|p| p.id == l.id() && matches!(p.page.shape(), Shape::Flows { .. })) {
                        prop_assert!(p.rect.h >= m.tall, "{:?} under {:?}", p.rect, m.tall);
                    }
                }
            }
        }
    }

    /// The least height takes no page away from pages that stand side by side: what a row of
    /// pages draws side by side without it, it draws with it. Leaving one out would give no page
    /// more height.
    #[test]
    fn the_least_height_leaves_out_no_page_that_stands_side_by_side(
        pages in prop::collection::vec(page(), 2..5),
        focus in any::<prop::sample::Index>(),
        at in viewport(),
        m in measures(),
    ) {
        let mut names = Vec::new();
        let path: Vec<_> = pages.into_iter().filter(|p| !names.contains(p) && { names.push(p.clone()); true }).map(|p| (1, p)).collect();
        if path.len() < 2 {
            return Ok(());
        }
        let focus = focus.index(path.len());
        let panes = Sketch::Path(path, focus).tree(Axis::Across);
        let saved = Saved { panes, left: Vec::new(), habits: Vec::new() };
        let t = load(&saved, &bare(Policy::default())).expect("a path of four pages at most");
        let axis = |a| axis_of(a, rows(&t)[0].0);
        let without = arrange(&t, at, &Measures { tall: Px(0), ..m });
        if without.tiles.len() > 1 && axis(&without) == Axis::Across {
            let with = arrange(&t, at, &m);
            prop_assert_eq!(drawn(&with), drawn(&without));
            prop_assert_eq!(axis(&with), Axis::Across);
        }
    }

    /// A row takes the first of its arrangements whose panes are all drawn whole in its rectangle,
    /// and its focused pane alone when none does: all of them on its axis, else on the other; else
    /// as many as fit beside a crumb row, on its axis if they can. It needs none where the row
    /// around it draws it alone and names what it leaves out. Where its lines stand has no say.
    #[test]
    fn a_row_takes_the_first_arrangement_that_fits((start, m, first, steps) in run()) {
        for (_, _, t, at) in states(&start, first, &steps) {
            let a = arrange(&t, at, &m);
            let lit = drawn(&a);
            let all = rows(&t);
            for (row, path) in &all {
                let alone = path.split_last().is_some_and(|(_, around)| {
                    all.iter().any(|(r, p)| p == around && r.lit(&lit).len() == 1)
                });
                let shown = row.lit(&lit);
                if shown.is_empty() {
                    continue;
                }
                let rect = given(&a, Part::Row(*row), path).expect("a drawn row has a rectangle");
                let focus = row.index();
                let parts = row.parts();
                let fits = |k: usize, axis| {
                    let row = if k < parts.len() && !alone { u64::from(m.row.0) } else { 0 };
                    (0..=parts.len() - k)
                        .filter(|&s| s <= focus && focus < s + k)
                        .any(|s| beside(&parts[s..s + k], axis, floor_at(&a, &t, path, &m), &m).into_iter().any(|(w, h)| w <= u64::from(rect.w.0) && h + row <= u64::from(rect.h.0)))
                };
                let chosen = (2..=parts.len())
                    .rev()
                    .flat_map(|k| [(k, row.axis), (k, other(row.axis))])
                    .find(|&(k, axis)| fits(k, axis));
                if let Some((k, axis)) = chosen {
                    prop_assert_eq!((shown.len(), axis_of(&a, *row)), (k, axis), "{:?}", path);
                } else {
                    prop_assert_eq!(shown, vec![focus], "{:?}", path);
                }
            }
        }
    }

    /// A larger viewport never draws fewer panes of a row drawn on both. A path may show fewer of its
    /// pages there, beside a pane that the smaller one has no room for.
    #[test]
    fn a_larger_viewport_never_shows_fewer_panes((start, m, first, steps) in run(), dw in 0u32..1600, dh in 0u32..1600) {
        for (_, _, t, at) in states(&start, first, &steps) {
            let larger = Viewport { w: Px(at.w.0 + dw), h: Px(at.h.0 + dh) };
            let lit = drawn(&arrange(&t, at, &m));
            let more = drawn(&arrange(&t, larger, &m));
            for (row, _) in rows(&t).into_iter().filter(|(row, _)| matches!(row.of, Of::Panes(_))) {
                let count = |lit| row.lit(lit).len();
                prop_assert!(count(&more) == 0 || count(&more) >= count(&lit), "{} at {:?}, {} at {:?}", count(&lit), at, count(&more), larger);
            }
        }
    }

    /// A tile `Opens::Beside` exactly when a link from it to a page of the shape it declares, which
    /// its path does not hold and which does not take its place, draws the two together.
    #[test]
    fn opens_says_whether_a_link_from_the_tile_is_drawn_beside_it((start, m, first, steps) in run()) {
        for (_, _, t, at) in states(&start, first, &steps) {
            for p in arrange(&t, at, &m).tiles {
                let from = act(t.clone(), Act::Focus(p.id));
                if from.panes().path().pages().iter().any(|l| *l.page() == p.page.opened()) {
                    continue;
                }
                let linked = act(from.clone(), Act::Link(p.page.opened()));
                let lit = drawn(&arrange(&linked, at, &m));
                let together = lit.contains(&p.id) && lit.contains(&linked.focused().id());
                prop_assert_eq!(p.opens == tiles::Opens::Beside, together);
            }
        }
    }

    /// While the desk has two panes or more, one tile of each drawn pane says it closes that pane's
    /// application. A lone pane cannot be closed, and nothing says so.
    #[test]
    fn a_tile_of_each_drawn_pane_closes_it((start, m, first, steps) in run()) {
        for (_, _, t, at) in states(&start, first, &steps) {
            let a = arrange(&t, at, &m);
            let lit = drawn(&a);
            let paths = t.panes().paths();
            let wanted: Vec<Pg> = paths.iter().filter(|_| paths.len() > 1)
                .filter(|p| p.pages().iter().any(|l| lit.contains(&l.id())))
                .map(|p| application(p.first().page()))
                .collect();
            let closes: Vec<Pg> = a.tiles.iter().filter_map(|t| t.closes.clone()).collect();
            prop_assert_eq!(closes, wanted);
        }
    }

    /// Where one pane is drawn there is one row of crumbs at most, and every page of that pane which
    /// is not drawn has its name in it.
    #[test]
    fn one_drawn_pane_has_one_row_of_crumbs((start, m, first, steps) in run()) {
        for (_, _, t, at) in states(&start, first, &steps) {
            let a = arrange(&t, at, &m);
            let lit = drawn(&a);
            let here = |p: &&tiles::Path<tiles::Leaf<Pg>>| p.pages().iter().any(|l| lit.contains(&l.id()));
            let paths = t.panes().paths();
            let shown: Vec<_> = paths.into_iter().filter(here).collect();
            let [path] = shown.as_slice() else { continue };
            prop_assert!(a.rows.len() <= 1);
            let named: Vec<_> = a.rows.iter().flat_map(|r| r.shown.iter().chain(&r.more)).map(|c| c.to).collect();
            prop_assert!(path.pages().iter().all(|l| lit.contains(&l.id()) || named.contains(&l.id())));
        }
    }

    /// `parse(print(t), &t)` is `t`, ids and lines too: a host that acts and then reads its own address again moves no
    /// line and loses no page that is running.
    #[test]
    fn the_address_round_trips((start, _m, first, steps) in run()) {
        for (_, _, t, _) in states(&start, first, &steps) {
            let s = print(&t);
            let back = parse(&s, &t);
            prop_assert_eq!(back, t, "{}", s);
        }
    }

    /// A page has one id for as long as it is in the path of one application: over an act, and over the address of
    /// any desk before it. No two pages of a desk have one id.
    #[test]
    fn a_page_keeps_its_id_in_its_path((start, _m, first, steps) in run()) {
        let all = states(&start, first, &steps);
        let first = print(&all[0].2);
        for (before, _, after, _) in &all {
            for (from, to) in [(before, after.clone()), (after, parse(&first, after))] {
                let (from, to) = (named(from), named(&to));
                for (id, name) in &to {
                    prop_assert_eq!(to.iter().filter(|(other, _)| other == id).count(), 1);
                    let stood = from.iter().find(|(_, n)| n == name);
                    prop_assert!(stood.is_none_or(|(old, _)| old == id), "{:?}", name);
                    prop_assert!(from.iter().all(|(old, n)| old != id || n == name), "{:?}", name);
                }
            }
        }
    }

    /// The present desk gives an address the places of its lines and nothing else.
    #[test]
    fn the_present_desk_gives_an_address_its_lines_alone((start, _m, first, steps) in run()) {
        let all = states(&start, first, &steps);
        let s = print(&all[all.len() - 1].2);
        let read = |present| shape(&parse(&s, present));
        for (_, _, t, _) in &all {
            prop_assert_eq!(read(t), read(&all[0].2));
        }
    }

    /// A history takes a focus as the entry read again only where the leaf it moves to was drawn
    /// before, a moved line and a desk against itself the same way, and a page that comes as a new
    /// entry.
    #[test]
    fn a_history_takes_a_move_by_what_comes_into_view((start, m, first, steps) in run()) {
        for (before, made, after, at) in states(&start, first, &steps) {
            prop_assert_eq!(entry(&after, &after, at, &m), Entry::Replace);
            let took = entry(&before, &after, at, &m);
            match made {
                Some(Act::Focus(_)) => {
                    let seen = arrange(&before, at, &m).tiles.iter().any(|t| t.id == after.focused().id());
                    prop_assert_eq!(took == Entry::Replace, seen);
                }
                Some(Act::Move(_) | Act::Put { .. }) if took == Entry::Replace => {
                    prop_assert!(arrange(&before, at, &m).tiles.iter().any(|t| t.id == after.focused().id()));
                }
                Some(Act::Slide { .. }) => prop_assert_eq!(took, Entry::Replace),
                _ => {}
            }
            if ids(&after).len() > ids(&before).len() {
                prop_assert_eq!(took, Entry::Push);
            }
        }
    }

    /// Every act keeps the desk well formed: lines in order, a page once in a path, an application in
    /// one path, and no more than the policy lets. It forgets no application: each is on a pane or
    /// kept.
    #[test]
    fn every_act_keeps_the_desk_well_formed((start, _m, first, steps) in run()) {
        for (was, _, t, _) in states(&start, first, &steps) {
            prop_assert_eq!(t.check(), Ok(()));
            prop_assert!(lost(&was, &t).is_empty());
        }
    }
}

/// The application of a page: the last of its chain.
pub(super) fn application(p: &Pg) -> Pg {
    chain(p).pop().unwrap_or_else(|| p.clone())
}

fn applications(t: &Desk<Pg>) -> Vec<Pg> {
    let paths = t.panes().paths().into_iter().chain(t.left());
    paths.map(|p| application(p.first().page())).collect()
}

/// The applications of `was` that `now` has no path of.
fn lost(was: &Desk<Pg>, now: &Desk<Pg>) -> Vec<Pg> {
    let there = applications(now);
    let mut all = applications(was);
    all.retain(|app| !there.contains(app));
    all
}

/// Whether a pane shows the application of `p`.
fn shows(t: &Desk<Pg>, p: &Pg) -> bool {
    let app = application(p);
    let on = |path: &&tiles::Path<Leaf<Pg>>| application(path.first().page()) == app;
    t.panes().paths().iter().any(on)
}

/// Each line between two panes: its axis, its place, and the row it is in.
fn between_panes(t: &Desk<Pg>) -> Vec<(Axis, Vec<Place>, Vec<usize>)> {
    let panes = |(row, steps): (Along<'_>, Vec<usize>)| match row.of {
        Of::Panes(_) => Some((row.axis, row.lines(), steps)),
        Of::Pages(_) => None,
    };
    rows(t).into_iter().filter_map(panes).collect()
}

/// The pages of the path in focus and the one of them in focus.
fn here(t: &Desk<Pg>) -> (Vec<Id>, Id) {
    let ids = t.panes().path().pages().into_iter().map(Leaf::id);
    (ids.collect(), t.focused().id())
}

proptest! {
    #![proptest_config(cases(256))]

    /// Twice is once.
    #[test]
    fn an_application_opened_twice_is_opened_once((start, _m, first, steps) in run(), p in page()) {
        for (_, _, t, _) in states(&start, first, &steps) {
            let once = open(t, &p);
            prop_assert_eq!(open(once.clone(), &p), once);
        }
    }

    /// Opening an application puts it in focus, moves no line between panes, and changes what one
    /// pane shows at most: none where a pane shows it already.
    #[test]
    fn an_application_opens_in_one_pane_and_moves_no_line_between_panes((start, _m, first, steps) in run(), p in page()) {
        for (_, _, t, _) in states(&start, first, &steps) {
            let opened = open(t.clone(), &p);
            prop_assert_eq!(application(opened.panes().path().first().page()), application(&p));
            prop_assert_eq!(between_panes(&opened), between_panes(&t));
            let (was, now) = (t.panes().paths(), opened.panes().paths());
            prop_assert_eq!(was.len(), now.len());
            let other = was.iter().zip(&now).filter(|(a, b)| a != b).count();
            prop_assert_eq!(other, usize::from(!shows(&t, &p)));
        }
    }

    /// An application whose pane was closed comes back with the pages it had and the page you were
    /// in, where its button is pressed.
    #[test]
    fn a_closed_pane_comes_back_as_it_was((start, _m, first, steps) in run()) {
        for (_, _, t, _) in states(&start, first, &steps) {
            for path in t.panes().paths() {
                let seen = act(t.clone(), Act::Focus(path.focused().id()));
                let closed = act(seen.clone(), Act::Leave(path.first().id()));
                if t.panes().paths().len() == 1 {
                    prop_assert_eq!(&closed, &seen);
                    continue;
                }
                let app = path.first().page();
                prop_assert!(!shows(&closed, app));
                prop_assert_eq!(here(&open(closed.clone(), app)), here(&seen));
                prop_assert_eq!(here(&act(closed, Act::Beside(app.clone()))), here(&seen));
            }
        }
    }

    /// Another application and then this one again is the desk as it was, every line with it, where
    /// no pane showed the other.
    #[test]
    fn another_application_and_this_one_again_is_the_desk_as_it_was((start, _m, first, steps) in run(), p in page()) {
        for (_, _, t, _) in states(&start, first, &steps) {
            if shows(&t, &p) {
                continue;
            }
            let this = t.panes().path().first().page().clone();
            let back = open(open(t.clone(), &p), &this);
            prop_assert_eq!(back.panes(), t.panes());
        }
    }

    /// Any page can stand beside any other: a link puts it in the path in focus whatever its
    /// application, and an application on no pane comes beside the focused pane while the desk has
    /// room.
    #[test]
    fn any_page_stands_beside_any_other((start, _m, first, steps) in run(), p in page()) {
        for (_, _, t, _) in states(&start, first, &steps) {
            let linked = act(t.clone(), Act::Link(p.clone()));
            prop_assert_eq!(linked.focused().page(), &p);
            let beside = act(t.clone(), Act::Beside(p.clone()));
            let panes = t.panes().paths().len();
            if shows(&t, &p) {
                prop_assert_eq!(beside, open(t, &p));
            } else if panes < bound(t.policy()) {
                prop_assert_eq!(beside.panes().paths().len(), panes + 1);
                prop_assert_eq!(application(beside.panes().path().first().page()), application(&p));
                for path in t.panes().paths() {
                    prop_assert!(ids(&beside).contains(&path.focused().id()));
                }
            } else {
                prop_assert_eq!(beside, t);
            }
        }
    }

    /// A link changes the path in focus alone. Where the path holds the page it moves the focus and
    /// nothing else.
    #[test]
    fn a_link_changes_the_path_in_focus_alone((start, _m, first, steps) in run(), p in page()) {
        for (_, _, t, _) in states(&start, first, &steps) {
            let linked = act(t.clone(), Act::Link(p.clone()));
            prop_assert_eq!(linked.left(), t.left());
            prop_assert_eq!(between_panes(&linked), between_panes(&t));
            let (was, now) = (t.panes().paths(), linked.panes().paths());
            prop_assert_eq!(was.len(), now.len());
            for (a, b) in was.iter().zip(&now) {
                prop_assert!(a == b || a.focused().id() == t.focused().id());
            }
            if let Some(l) = t.panes().path().pages().into_iter().find(|l| *l.page() == p) {
                prop_assert_eq!(act(t.clone(), Act::Focus(l.id())), linked);
            }
        }
    }

    /// After a link, or an application opened, Back reads the address there was: it shows the pages
    /// and the focus of before, and forgets no application.
    #[test]
    fn back_shows_what_was_there((start, _m, first, steps) in run(), p in page()) {
        for (_, _, t, _) in states(&start, first, &steps) {
            for a in [Act::Link(p.clone()), Act::Open(p.clone()), Act::Beside(p.clone())] {
                let after = act(t.clone(), a);
                let back = parse(&print(&t), &after);
                prop_assert_eq!(back.check(), Ok(()));
                prop_assert_eq!(shape(&back), shape(&t));
                prop_assert!(lost(&after, &back).is_empty());
            }
        }
    }

    /// The address an act comes to, read by the desk before the act, is the desk after it, so a page can
    /// draw the button of each application, "Beside" and "Close" as links. An application opened has
    /// each line where the act leaves it. A row that gains or loses a pane may have a line elsewhere:
    /// the address does not say between which two the pane came or went.
    #[test]
    fn an_act_is_the_address_it_comes_to((start, m, first, steps) in run(), p in page()) {
        let left = |d: &Desk<Pg>| {
            let pages = |path: &Path<Leaf<Pg>>| path.map(&|l| l.page().clone());
            d.left().iter().map(pages).collect::<Vec<_>>()
        };
        for (_, _, t, at) in states(&start, first, &steps) {
            let read = |after: &Desk<Pg>| parse(&print(after), &t);
            let opened = open(t.clone(), &p);
            prop_assert_eq!(pages(&read(&opened)), pages(&opened));
            let heads = arrange(&t, at, &m).tiles.into_iter().filter(|x| x.closes.is_some());
            let closed = heads.map(|x| Act::Leave(x.id));
            for a in closed.chain([Act::Open(p.clone()), Act::Beside(p.clone())]) {
                let after = act(t.clone(), a);
                prop_assert_eq!(shape(&read(&after)), shape(&after));
                prop_assert_eq!(left(&read(&after)), left(&after));
            }
        }
    }

    /// `stands` says what a press of an application's name does. The one in focus is unchanged by it;
    /// one on another pane takes the focus, and is drawn already or not; one on no pane can come
    /// beside the page in focus exactly where the two are then drawn together.
    #[test]
    fn stands_says_where_an_application_is((start, m, first, steps) in run(), p in page()) {
        for (_, _, t, at) in states(&start, first, &steps) {
            let opened = open(t.clone(), &p);
            let on = |d: &Desk<Pg>, id| drawn(&arrange(d, at, &m)).contains(&id);
            let wanted = if opened == t {
                Stands::Focused
            } else if shows(&t, &p) {
                if on(&t, opened.focused().id()) { Stands::Drawn } else { Stands::Behind }
            } else {
                let grown = act(t.clone(), Act::Beside(p.clone()));
                let fits = grown != t && on(&grown, t.focused().id());
                if fits { Stands::Fits } else { Stands::Away }
            };
            prop_assert_eq!(stands(&t, &p, at, &m), wanted);
        }
    }

    /// A link from a page on the page's chain opens the pages between them first, so the path is the
    /// chain in order, and its address is the page's own.
    #[test]
    fn a_link_from_a_page_on_the_chain_is_the_pages_bare_address(p in page(), from in 0usize..3, policy in policy()) {
        let mut wanted = chain(&p);
        wanted.reverse();
        wanted.push(p.clone());
        if wanted.len() > bound(policy) {
            return Ok(());
        }
        let mut t = Desk::new(&p, policy);
        for q in wanted.iter().skip(1).take(from) {
            t = act(t, Act::Link(q.clone()));
        }
        let linked = act(t, Act::Link(p.clone()));
        let path = linked.panes().path().pages().into_iter().map(|l| l.page().clone());
        prop_assert_eq!(path.collect::<Vec<_>>(), wanted);
        prop_assert_eq!(print(&linked), p.print());
    }

    /// Under `Beside::Insert` a link in a path with room for one more page closes none, and in a
    /// full one the page takes the place of one other.
    #[test]
    fn a_link_that_inserts_closes_one_page_at_most((start, _m, first, steps) in run(), p in page()) {
        let start = (start.0, start.1.with_beside(Beside::Insert));
        for (_, _, t, _) in states(&start, first, &steps) {
            let from = t.focused().page();
            let path = here(&t).0;
            if chained(&p, from) || alike(&p, from) || t.panes().path().pages().iter().any(|l| *l.page() == p) {
                continue;
            }
            let now = here(&act(t.clone(), Act::Link(p.clone()))).0;
            let gone = path.iter().filter(|id| !now.contains(id)).count();
            prop_assert_eq!(gone, usize::from(path.len() == bound(t.policy())));
            prop_assert_eq!(now.first(), path.first());
        }
    }
}

/// A link that added one page to the path, then `Close`, gives the desk back, every line where it
/// stood; a link that opens a chain first is left out. The law reaches its assertion in at least a
/// third of the links made where the policy's bound leaves the path room for one more page.
#[test]
fn a_link_then_close_is_the_identity_where_the_link_added_a_page() {
    let config = cases(256);
    let total = config.cases;
    let mut runner = TestRunner::new(config);
    let reached = Cell::new(0u32);
    let tried = Cell::new(0u32);
    let result = runner.run(&(run(), page()), |((start, _m, first, steps), p)| {
        for (_, _, t, _) in states(&start, first, &steps) {
            let from = t.focused().page();
            let pages_of = |t: &Desk<Pg>| t.panes().path().pages().len();
            if chained(&p, from) || alike(&p, from) || pages_of(&t) == bound(t.policy()) {
                continue;
            }
            tried.set(tried.get() + 1);
            let linked = act(t.clone(), Act::Link(p.clone()));
            if pages_of(&linked) == pages_of(&t) + 1 {
                reached.set(reached.get() + 1);
                prop_assert_eq!(pages(&act(linked, Act::Close)), pages(&t));
            }
        }
        Ok(())
    });
    result.expect("a link then close is the identity");
    let (reached, tried) = (reached.get(), tried.get());
    eprintln!("a link then close: {reached} of {tried} links added a page, over {total} runs");
    assert!(reached * 3 >= tried, "{reached} of {tried}");
}

proptest! {
    /// `parse` answers a well-formed desk for any string: grammar characters, escapes, and
    /// thousands of nested rows among them.
    #[test]
    fn parse_answers_a_well_formed_desk_for_any_string(start in start(), s in address()) {
        let t = desk(&start);
        let back = parse(&s, &t);
        prop_assert_eq!(back.check(), Ok(()));
        prop_assert!(lost(&t, &back).is_empty());
        prop_assert_eq!(print(&parse(&print(&back), &back)), print(&back));
    }
}

/// A string that may be an address: characters of the grammar, any characters, and rows nested by
/// the thousand.
pub(super) fn address() -> impl Strategy<Value = String> {
    prop_oneof![
        "[|>()'*,~%:0-9a-z/ -]{0,60}",
        ".{0,40}",
        (1usize..20000, "[>|-]", "'?")
            .prop_map(|(n, a, f)| format!("list/0~|({}", format!("{a}({f}").repeat(n))),
        (1usize..5000).prop_map(|n| format!(
            "list/0~|({}*{}",
            "|(a,-(b,".repeat(n),
            ")".repeat(2 * n + 1)
        )),
    ]
}

/// Whether a link to `p` from `from` takes the place of `from`.
fn alike(p: &Pg, from: &Pg) -> bool {
    p.kind() == from.kind() && application(p) == application(from)
}

/// Whether a link to `p` from `from` opens pages of `p`'s chain before it: `from` is on the chain
/// past its first page.
fn chained(p: &Pg, from: &Pg) -> bool {
    chain(p).iter().skip(1).any(|q| q == from)
}

/// The pages `p` is opened from, nearest first, up to its application.
fn chain(p: &Pg) -> Vec<Pg> {
    let mut all = Vec::new();
    let mut at = p.clone();
    while at.home() != at {
        at = at.home();
        all.push(at.clone());
    }
    all
}
