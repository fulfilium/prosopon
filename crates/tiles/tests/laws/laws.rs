//! The laws of `docs/windows.md`, by its numbers. Law 6 has no test: `picture` takes the desktop by
//! reference and no act reads a size, so a resize has nothing to change. Law 11 is `check`.

use proptest::prelude::*;
use tiles::{
    Act, Address, Asked, At, Between, Desktop, Divider, Drawn, Home, Page, Picture, Place, Pull,
    Rect, Room, Side, To, Up, act, load, parse, picture, print, save, spot, up,
};

use super::page::{Pg, pages, way};
use super::walks::{
    begins, crowds, desks, forest, kept, meant, opens, pressed, presses, pull, side, sight, sizes,
    unlined,
};

/// Whether `inner` is all in `outer`.
fn inside(inner: Rect, outer: Rect) -> bool {
    inner.x >= outer.x
        && inner.y >= outer.y
        && inner.x + inner.w <= outer.x + outer.w
        && inner.y + inner.h <= outer.y + outer.h
}

fn apart(a: Rect, b: Rect) -> bool {
    a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y
}

/// How many of `before` are not in `after`.
fn lost<T: PartialEq>(before: &[T], after: &[T]) -> usize {
    before.iter().filter(|w| !after.contains(w)).count()
}

fn stacks(d: &Desktop<Pg>) -> Vec<Vec<Pg>> {
    d.windows().map(|at| d.around(at)).collect()
}

proptest! {
    // Most desktops have no line where a law about a drag wants one.
    #![proptest_config(ProptestConfig { max_global_rejects: 1 << 20, ..ProptestConfig::default() })]

    /// Laws 1 and 11, and that every act keeps what the types leave open.
    #[test]
    fn a_page_stands_once_and_the_desktop_is_well_formed((d, size, m) in desks()) {
        prop_assert_eq!(d.check(), Ok(()));
        let open: Vec<Pg> = picture(&d, size, &m).open().copied().collect();
        let mut standing: Vec<Pg> = stacks(&d).concat();
        prop_assert_eq!(open.len(), standing.len());
        for page in open {
            let k = standing.iter().position(|p| *p == page);
            prop_assert!(k.is_some(), "{page:?} is said to be open twice, or is not");
            standing.swap_remove(k.expect("just seen"));
        }
    }

    /// Law 2.
    #[test]
    fn the_names_are_the_chain_of_the_deepest_page((d, size, m) in desks()) {
        for shown in picture(&d, size, &m).windows {
            let open = d.around(&shown.pages[0].page);
            let names: Vec<Pg> = shown.names.iter().map(|n| n.page).collect();
            prop_assert_eq!(&names, &way(*open.last().expect("a window has a page")));
            let over: Vec<Pg> = shown.names.iter().filter(|n| n.at != At::Over).map(|n| n.page).collect();
            prop_assert_eq!(over, open);
        }
    }

    /// Law 3.
    #[test]
    fn opening_what_is_open_changes_only_the_focus((d, size, m) in desks(), k in 0usize..40) {
        let open: Vec<Pg> = picture(&d, size, &m).open().copied().collect();
        let page = open[k % open.len()];
        let after = act(d.clone(), Act::Open { page, spot: spot(&d, &page, size, &m) });
        prop_assert_eq!(*after.focused(), page);
        prop_assert_eq!(forest(&after), forest(&d));
        let mut order = begins(&d);
        let own = d.around(&page)[0];
        order.retain(|p| *p != own);
        order.insert(0, own);
        prop_assert_eq!(begins(&after), order);
    }

    /// Law 3, where a list is shown around its thing.
    #[test]
    fn a_list_opened_over_what_stands_begins_that_window_and_points_at_it((d, size, m) in desks(), page in pages()) {
        let below = d.windows().copied().find(|at| *at != page && way(*at).contains(&page));
        prop_assume!(d.around(&page).is_empty());
        prop_assume!(!way(page).iter().any(|p| !d.around(p).is_empty()));
        let after = act(d.clone(), Act::Open { page, spot: spot(&d, d.focused(), size, &m) });
        if let Some(below) = below {
            prop_assert_eq!(*after.focused(), page);
            prop_assert_eq!(d.windows().count(), after.windows().count());
            prop_assert_eq!(after.around(&page)[0], page);
            let next = way(below).into_iter().skip_while(|p| *p != page).nth(1);
            prop_assert!(!after.around(&next.expect("below it")).is_empty());
        } else {
            // An application's first page opens where you were in it.
            prop_assert_eq!(after.around(&page)[0], way(page)[0]);
            prop_assert!(*after.focused() == page || way(page).len() == 1);
        }
    }

    /// Law 4, for Take out: also the focus comes back where a person presses the page it was on.
    #[test]
    fn take_out_then_close_is_the_desktop_of_before_but_for_the_focus((d, size, m) in desks(), k in 0usize..40) {
        let open: Vec<Pg> = picture(&d, size, &m).open().copied().collect();
        let page = open[k % open.len()];
        prop_assume!(d.around(&page)[0] != page);
        let spot = spot(&d, &page, size, &m);
        let room = spot.room.clone();
        let out = act(d.clone(), Act::TakeOut { page, spot: spot.clone() });
        prop_assert_eq!(*out.focused(), page);
        prop_assert_eq!(out.around(&page)[0], page);
        // A window that the eighth let go is not in this.
        prop_assume!(room == Room::Enough);
        let back = act(out, Act::Close(page));
        prop_assert_eq!(forest(&back), forest(&d));
        prop_assert_eq!(begins(&back), begins(&d));
        // Above it, a person who takes a page out has now been in it.
        if way(*d.focused()).contains(&page) && d.around(d.focused()).contains(&page) {
            let again = act(back, Act::Open { page: *d.focused(), spot });
            prop_assert_eq!(again, d);
        }
    }

    /// Law 4, for a mention: exactly, but for whether you were in the mentioned page, where it is a
    /// list.
    #[test]
    fn a_mention_then_close_is_the_desktop_of_before((d, size, m) in desks(), to in pages()) {
        let from = *d.focused();
        prop_assume!(d.around(&to).is_empty() && !way(from).contains(&to) && !way(to).contains(&from));
        let spot = spot(&d, &from, size, &m);
        prop_assume!(spot.room == Room::Enough);
        let back = act(act(d.clone(), Act::Go { from, to, spot }), Act::Close(to));
        let but = |d: &Desktop<Pg>| {
            let mut kept = kept(d);
            let points = kept["points"].as_array_mut().expect("a list");
            for point in points {
                let page = Pg::parse(point["to"].as_str().expect("an address")).expect("a page");
                if page.home() == to {
                    point["last"] = "Either".into();
                }
            }
            kept
        };
        prop_assert_eq!(but(&back), but(&d));
    }

    /// Law 5: an act changes the pages of one window, and one that moves or turns nothing in a
    /// window changes none. Where a window goes, its page is under its list again, so those acts are
    /// not in this.
    #[test]
    fn an_act_changes_one_window((d, size, m) in desks(), press in presses()) {
        let Some(did) = meant(&d, &press, size, &m) else { return Ok(()) };
        let may = match &did {
            Act::Go { spot, .. } | Act::Open { spot, .. } | Act::TakeOut { spot, .. } if spot.room != Room::Enough => return Ok(()),
            Act::Close(_) | Act::Gone(_) => return Ok(()),
            Act::Go { .. } | Act::Open { .. } | Act::TakeOut { .. } | Act::Turn { .. } => 1,
            Act::Slide(_) | Act::Swap(..) | Act::Put { .. } => 0,
        };
        let after = act(d.clone(), did);
        prop_assert!(lost(&stacks(&d), &stacks(&after)) <= may);
        prop_assert!(after.windows().count() >= d.windows().count());
    }

    /// Law 7.
    #[test]
    fn the_focus_is_drawn((d, size, m) in desks()) {
        let seen = picture(&d, size, &m);
        let names = seen.windows.iter().flat_map(|w| w.names.iter().map(move |n| (w, n)));
        let focus: Vec<_> = names.filter(|(_, n)| n.at == At::Focus).collect();
        prop_assert_eq!(focus.len(), 1);
        let (window, name) = focus[0];
        prop_assert_eq!(name.page, *d.focused());
        prop_assert!(window.pages.iter().any(|p| p.page == name.page));
    }

    /// The windows in sight and the lines between them cover the desktop, and nothing is over
    /// anything else.
    #[test]
    fn what_is_drawn_covers_the_desktop((d, size, m) in desks()) {
        let seen = picture(&d, size, &m);
        let area = |r: Rect| u128::from(r.w.0) * u128::from(r.h.0);
        let between = seen.lines.iter().filter(|l| l.drawn == Drawn::Between);
        let between = between.filter(|l| matches!(l.line, Between::Windows { .. }));
        let windows: Vec<Rect> = seen.windows.iter().map(|w| w.rect).collect();
        let all: Vec<Rect> = windows.iter().copied().chain(between.map(|l| l.rect)).collect();
        prop_assert_eq!(all.iter().map(|r| area(*r)).sum::<u128>(), u128::from(size.w.0) * u128::from(size.h.0));
        for (i, a) in all.iter().enumerate() {
            prop_assert!(all[i + 1..].iter().all(|b| apart(*a, *b)));
        }
        for window in &seen.windows {
            let mut parts = vec![window.over];
            parts.extend(window.pages.iter().map(|p| p.rect));
            let own = seen.lines.iter().filter(|l| !windows.contains(&l.rect) && inside(l.rect, window.rect) && area(l.rect) > 0);
            parts.extend(own.map(|l| l.rect));
            prop_assert!(parts.iter().all(|p| inside(*p, window.rect)));
            prop_assert_eq!(parts.iter().map(|r| area(*r)).sum::<u128>(), area(window.rect), "{:?}", parts);
        }
    }

    /// Law 8: every line between windows stands where it stood, unless the drag pulls a side that
    /// waits into sight or gives one room to come, and so does each line in a window whose rectangle
    /// did not change and in which no two kinds stand between which the drag puts a line. Past
    /// `Place::PARTS` pixels a place is no whole pixel.
    #[test]
    fn a_drag_moves_one_line((d, size, m) in desks(), k in 0usize..9, pull in pull()) {
        prop_assume!(size.w.0 <= u32::from(Place::PARTS));
        let before = picture(&d, size, &m);
        prop_assume!(!before.lines.is_empty());
        let moved = &before.lines[k % before.lines.len()];
        let Some(did) = moved.pulled(pull) else { return Ok(()) };
        let place = matches!(&did, Act::Slide(slide) if matches!(slide.to, To::Place(_))).then_some(pull);
        let writes: Vec<Between<Pg>> = match &did {
            Act::Slide(slide) => std::iter::once(&slide.line).chain(slide.still.iter().map(|s| &s.0)).cloned().collect(),
            other => panic!("a line answers {other:?}"),
        };
        let after = act(d.clone(), did);
        prop_assert_eq!(stacks_sorted(&after), stacks_sorted(&d));
        let seen = picture(&after, size, &m);
        prop_assume!(sight(&after, &seen) == sight(&d, &before));
        let named = |line: &Divider<Pg>, d: &Desktop<Pg>| match &line.line {
            Between::Windows { first, second } => (d.around(first), d.around(second)),
            Between::Pages { first, second, .. } => (vec![*first], vec![*second]),
        };
        let now = |line: &Divider<Pg>| {
            let own = named(line, &d);
            seen.lines.iter().find(|l| l.drawn == Drawn::Between && named(l, &after) == own)
        };
        for line in before.lines.iter().filter(|l| l.line != moved.line && l.drawn == Drawn::Between) {
            if let Between::Windows { .. } = line.line {
                prop_assert!(now(line).is_some_and(|now| stands(now, line)), "{line:?} moved to {:?}", now(line));
            }
        }
        for (window, now) in before.windows.iter().zip(&seen.windows) {
            let open = d.around(&window.pages[0].page);
            let written = |line: &Between<Pg>| match line {
                Between::Windows { .. } => false,
                Between::Pages { first, second, .. } => {
                    open.windows(2).any(|two| (two[0].kind(), two[1].kind()) == (first.kind(), second.kind()))
                }
            };
            if now.rect == window.rect && !writes.iter().any(written) {
                prop_assert_eq!(&now.pages, &window.pages);
            }
        }
        let Some(place) = place else { return Ok(()) };
        // Where the drag shows no other page beside the two, the line is where it was let go, or on a
        // notch near that, and each other line of the window stands still.
        let pages = |seen: &Picture<Pg>| -> Vec<Pg> { seen.windows.iter().flat_map(|w| &w.pages).map(|p| p.page).collect() };
        if let Between::Windows { .. } = moved.line {
            prop_assert!(now(moved).is_some());
        }
        if moved.drawn == Drawn::Between && pages(&seen) == pages(&before) {
            let there = now(moved).expect("both its sides are in sight");
            if let Pull::To(x) = place {
                let x = x.max(moved.range.start).min(moved.range.end);
                prop_assert!(there.at.0.abs_diff(x.0) <= m.divider.0 / 2 + 1, "{:?} for {x:?}", there.at);
            }
            if let Between::Pages { .. } = moved.line {
                for line in before.lines.iter().filter(|l| l.line != moved.line && l.drawn == Drawn::Between) {
                    if let (Between::Pages { first, .. }, Between::Pages { first: own, .. }) = (&line.line, &moved.line)
                        && d.around(first) == d.around(own)
                    {
                        prop_assert!(now(line).is_some_and(|now| stands(now, line)), "{line:?} moved to {:?}", now(line));
                    }
                }
            }
        } else if let (Between::Pages { first, second, .. }, Drawn::Between) = (&moved.line, moved.drawn) {
            // Another may come beside them, and neither of the two goes, but of four pages one can.
            let both = pages(&seen).contains(first) && pages(&seen).contains(second);
            prop_assert!(both || d.around(first).len() > 3, "{first:?} or {second:?} went");
        }
    }

    /// A tap on a grey bar brings what waits there into sight. Of four pages, the lines that stand
    /// still are then put and ask for less, so a page at the other end may come and not this one.
    #[test]
    fn a_tap_on_a_bar_shows_both_sides((d, size, m) in desks()) {
        let seen = picture(&d, size, &m);
        for bar in seen.lines.iter().filter(|l| l.drawn != Drawn::Between) {
            let after = act(d.clone(), bar.pulled(Pull::Round).expect("a bar goes to the middle"));
            let now = picture(&after, size, &m);
            let line = now.lines.iter().find(|l| l.line == bar.line && l.axis == bar.axis);
            let four = matches!(&bar.line, Between::Pages { first, .. } if d.around(first).len() > 3);
            prop_assert!(four || line.is_some_and(|l| l.drawn == Drawn::Between), "{bar:?} is {line:?}");
        }
        for window in &seen.windows {
            let bars: Vec<_> = seen.lines.iter().filter(|l| l.drawn != Drawn::Between && inside(l.rect, window.rect)).collect();
            for (i, bar) in bars.iter().enumerate() {
                let twice = |b: &&&Divider<Pg>| b.axis == bar.axis && b.drawn == bar.drawn && inside(b.rect, window.rect) && b.rect.w.0 > 0 && b.rect.h.0 > 0 && bar.rect == b.rect;
                prop_assert!(!bars[i + 1..].iter().any(|b| twice(&b)));
            }
        }
    }

    /// Law 8b, where the first drag brought no window in sight: a line that stood free in front of it
    /// is put by the second, and holds it there.
    #[test]
    fn a_drag_back_shows_what_was_there((d, size, m) in desks(), k in 0usize..9, pull in pull()) {
        prop_assume!(size.w.0 <= u32::from(Place::PARTS));
        let before = picture(&d, size, &m);
        prop_assume!(!before.lines.is_empty());
        let moved = &before.lines[k % before.lines.len()];
        prop_assume!(moved.drawn == Drawn::Between);
        let Some(did) = moved.pulled(pull) else { return Ok(()) };
        prop_assume!(matches!(&did, Act::Slide(slide) if matches!(slide.to, To::Place(_))));
        let there = act(d.clone(), did);
        let seen = picture(&there, size, &m);
        prop_assume!(sight(&there, &seen) == sight(&d, &before));
        let Some(line) = seen.lines.iter().find(|l| l.line == moved.line) else { return Ok(()) };
        let Some(did) = line.pulled(Pull::To(moved.at)) else { return Ok(()) };
        let back = act(there, did);
        let again = picture(&back, size, &m);
        // It settles on a notch near where it was.
        prop_assume!(again.lines.iter().any(|l| l.line == moved.line && l.at == moved.at));
        prop_assert_eq!(sight(&back, &again), sight(&d, &before));
    }

    /// A push to the edge takes that side out of sight and leaves the other, and the focus changes
    /// only where it was in what was pushed away.
    #[test]
    fn a_push_to_the_edge_leaves_the_other_side_in_sight((d, size, m) in desks(), k in 0usize..9, off in side()) {
        let before = picture(&d, size, &m);
        prop_assume!(!before.lines.is_empty());
        let moved = &before.lines[k % before.lines.len()];
        let Some(did) = moved.pulled(Pull::Off(off)) else { return Ok(()) };
        let after = act(d.clone(), did);
        let seen = picture(&after, size, &m);
        let (Between::Windows { first, second } | Between::Pages { first, second, .. }) = &moved.line;
        let (away, stays) = match off {
            Side::First => (first, second),
            Side::Second => (second, first),
        };
        prop_assert!(seen.out.contains(away), "{away:?} is still in sight");
        let was_away = !seen.windows.iter().flat_map(|w| &w.pages).any(|p| p.page == *d.focused());
        prop_assert_eq!(after.focused() == d.focused(), !was_away);
        if let Between::Pages { .. } = moved.line {
            // Of four pages, the lines that are carried ask for less, and another run can fit.
            prop_assert!(!seen.out.contains(stays) || d.around(stays).len() > 3);
        } else if moved.drawn == Drawn::Between {
            // Every other window in sight still is, unless it was on the side that went.
            let gone = before.windows.iter().filter(|w| !seen.windows.iter().any(|now| now.close == w.close || now.pages.iter().any(|p| w.pages.contains(p))));
            for window in gone {
                prop_assert!(seen.out.contains(&window.pages[0].page));
            }
        }
    }

    /// Law 9.
    #[test]
    fn a_window_that_goes_moves_only_the_side_beside_it((d, size, m) in desks(), k in 0usize..40) {
        prop_assume!(d.windows().count() > 1);
        let page = *d.windows().nth(k % d.windows().count()).expect("counted");
        let before = picture(&d, size, &m);
        let after = act(d.clone(), Act::Close(page));
        let seen = picture(&after, size, &m);
        let beside = beside(&forest(&d), &serde_json::json!(d.around(&page))).expect("it has a split");
        for (was, begin) in before.windows.iter().zip(sight(&d, &before)) {
            let now = seen.windows.iter().zip(sight(&after, &seen)).find(|(_, b)| *b == begin);
            if let Some((now, _)) = now
                && !beside.contains(&d.around(&begin))
            {
                prop_assert_eq!(now.rect, was.rect);
            }
        }
    }

    /// Law 10.
    #[test]
    fn a_printed_desktop_reads_back_as_itself((d, _, _) in desks(), (other, _, _) in desks()) {
        let address = print(&d);
        prop_assert_eq!(parse(&address, &d), Some(Asked::Desktop(d.clone())));
        let read = match parse(&address, &other) {
            Some(Asked::Desktop(read)) => read,
            asked => return Err(TestCaseError::fail(format!("{address} reads as {asked:?}"))),
        };
        prop_assert_eq!(read.check(), Ok(()));
        prop_assert_eq!(unlined(&forest(&read)), unlined(&forest(&d)));
        prop_assert_eq!(read.windows().collect::<Vec<_>>(), d.windows().collect::<Vec<_>>());
        let (_, tree) = address.split_once('~').expect("a desktop prints its tree");
        prop_assert!(tree.chars().all(|c| c.is_ascii_alphanumeric() || "._~".contains(c)), "{tree}");
    }

    /// A tree that does not read leaves its head, and what reads prints as it was written.
    #[test]
    fn a_damaged_address_asks_for_its_head((d, _, _) in desks(), at in 0usize..400, with in "[a-z0-9._~%]{0,3}", cut in 0usize..4) {
        let address = print(&d);
        let head = address.find('~').expect("a tree");
        let at = head + at % (address.len() - head);
        let end = (at + cut).min(address.len());
        let damaged = format!("{}{with}{}", &address[..at], &address[end..]);
        prop_assume!(damaged[head..].starts_with('~') || damaged.len() == head);
        match parse(&damaged, &d) {
            Some(Asked::Page(page)) => prop_assert_eq!(page, *d.focused()),
            Some(Asked::Desktop(read)) => {
                prop_assert_eq!(read.check(), Ok(()));
                prop_assert_eq!(print(&read), damaged);
            }
            None => prop_assert!(false, "the head reads"),
        }
    }

    #[test]
    fn a_kept_desktop_loads_as_itself((d, _, _) in desks()) {
        let text = serde_json::to_string(&save(&d)).expect("plain data");
        let saved = serde_json::from_str(&text).expect("what was written");
        prop_assert_eq!(load(saved), Ok(d));
    }

    /// Seven wait at most. The window that goes is, of those out of sight once the new one is drawn,
    /// the one left longest ago, and no other goes.
    #[test]
    fn the_eighth_that_waits_goes((d, size, m) in crowds(), press in opens()) {
        let Some(did) = meant(&d, &press, size, &m) else { return Ok(()) };
        // The desktop with the new window and with every other.
        let mut with_all = did.clone();
        let (Act::Go { spot, .. } | Act::Open { spot, .. } | Act::TakeOut { spot, .. }) = &mut with_all else { return Ok(()) };
        spot.room = Room::Enough;
        let all = act(d.clone(), with_all);
        let after = act(d.clone(), did);
        if all.windows().count() == d.windows().count() {
            prop_assert_eq!(after, all);
            return Ok(());
        }
        let seen = sight(&all, &picture(&all, size, &m));
        let waiting: Vec<Pg> = begins(&all).into_iter().filter(|begin| !seen.contains(begin)).collect();
        let expected = match waiting.last() {
            Some(longest) if waiting.len() > 7 => act(all, Act::Close(*longest)),
            Some(_) | None => all,
        };
        prop_assert_eq!(after, expected);
    }

    /// `‹` goes one level up and says where, and from everywhere it comes to Home.
    #[test]
    fn up_says_what_it_shows((d, _, _) in desks()) {
        let mut d = d;
        for _ in 0..200 {
            match up(&d) {
                Up::Home => {
                    prop_assert_eq!(way(*d.focused()).len(), 1);
                    return Ok(());
                }
                Up::Does { act: did, shows } => {
                    d = act(d, did);
                    prop_assert_eq!(*d.focused(), shows);
                }
            }
        }
        prop_assert!(false, "it never came to Home");
    }

    /// An act may name pages that this desktop does not have.
    #[test]
    fn a_press_seen_on_another_desktop_keeps_this_one_well_formed((d, size, m) in desks(), (other, _, _) in desks(), press in presses()) {
        if let Some(did) = meant(&other, &press, size, &m) {
            prop_assert_eq!(act(d, did).check(), Ok(()));
        }
    }

    #[test]
    fn any_size_can_be_seen((d, _, m) in desks(), size in sizes(), press in presses()) {
        prop_assert_eq!(pressed(d, &press, size, &m).check(), Ok(()));
    }
}

fn stacks_sorted(d: &Desktop<Pg>) -> Vec<String> {
    let mut all: Vec<String> = stacks(d).iter().map(|w| format!("{w:?}")).collect();
    all.sort();
    all
}

fn stands(now: &Divider<Pg>, before: &Divider<Pg>) -> bool {
    now.drawn == before.drawn && now.axis == before.axis && now.at.0.abs_diff(before.at.0) <= 1
}

/// The windows on the other side of the split that has the window `gone` on one side.
fn beside(forest: &serde_json::Value, gone: &serde_json::Value) -> Option<Vec<Vec<Pg>>> {
    let split = forest
        .as_array()
        .filter(|s| s.len() == 3 && s[0].is_array() && s[2].is_array())?;
    if split[0] == *gone {
        Some(all(&split[2]))
    } else if split[2] == *gone {
        Some(all(&split[0]))
    } else {
        beside(&split[0], gone).or_else(|| beside(&split[2], gone))
    }
}

fn all(forest: &serde_json::Value) -> Vec<Vec<Pg>> {
    match forest.as_array() {
        Some(s) if s.len() == 3 && s[0].is_array() && s[2].is_array() => {
            [all(&s[0]), all(&s[2])].concat()
        }
        _ => vec![serde_json::from_value(forest.clone()).expect("a window's pages")],
    }
}
