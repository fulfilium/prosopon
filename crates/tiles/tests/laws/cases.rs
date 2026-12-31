//! The pictures of `docs/windows.md`, and each case that its laws name as an exception, so that
//! nobody repairs one.

use tiles::{
    Act, Asked, At, Between, Desktop, Drawn, Entry, Line, Pull, Px, Room, Side, Size, Up, act,
    entry, parse, picture, print, spot, up,
};

use super::page::Pg::{self, Ask, Letter, Mail, Part, Step, Todo, Todos};
use super::page::{M, PHONE, WIDE, size};
use super::walks::{Desk, forest, kept};

fn go(d: &Desk, from: Pg, to: Pg, size: Size) -> Desk {
    let spot = spot(d, &from, size, &M);
    act(d.clone(), Act::Go { from, to, spot })
}

fn open(d: &Desk, page: Pg, size: Size) -> Desk {
    let spot = spot(d, d.focused(), size, &M);
    act(d.clone(), Act::Open { page, spot })
}

fn take_out(d: &Desk, page: Pg, size: Size) -> Desk {
    let spot = spot(d, &page, size, &M);
    act(d.clone(), Act::TakeOut { page, spot })
}

fn close(d: &Desk, page: Pg) -> Desk {
    act(d.clone(), Act::Close(page))
}

fn turn(d: &Desk, from: Pg, to: Pg) -> Desk {
    act(d.clone(), Act::Turn { from, to })
}

/// The pages in sight, window for window.
fn seen(d: &Desk, size: Size) -> Vec<Vec<Pg>> {
    let windows = picture(d, size, &M).windows.into_iter();
    windows
        .map(|w| w.pages.iter().map(|p| p.page).collect())
        .collect()
}

/// `d` after `pull` at its line `k`.
fn pulled(d: &Desk, size: Size, k: usize, pull: Pull) -> Desk {
    let did = picture(d, size, &M).lines[k].pulled(pull);
    act(d.clone(), did.expect("the line moves"))
}

/// The place of the first line between two windows, or between two pages.
fn line_windows(d: &Desk, size: Size) -> usize {
    line(d, size, |l| matches!(l, Between::Windows { .. }))
}

fn line_pages(d: &Desk, size: Size) -> usize {
    line(d, size, |l| matches!(l, Between::Pages { .. }))
}

fn line(d: &Desk, size: Size, is: impl Fn(&Between<Pg>) -> bool) -> usize {
    let lines = picture(d, size, &M).lines;
    lines.iter().position(|l| is(&l.line)).expect("it is drawn")
}

fn todo() -> Desk {
    Desktop::new(&Todo(0))
}

fn with_letter(size: Size) -> Desk {
    go(&todo(), Todo(0), Letter(1), size)
}

/// Pictures 1 to 3.
#[test]
fn on_a_phone_a_letter_covers_its_todo_and_the_line_pulls_it_down() {
    let one = picture(&todo(), PHONE, &M);
    assert_eq!(seen(&todo(), PHONE), [[Todo(0)]]);
    // The list of the same window waits behind the bar, at the top.
    assert_eq!(one.lines.len(), 1);
    assert_eq!(one.lines[0].drawn, Drawn::Waits(Side::First));
    assert!(matches!(one.lines[0].line, Between::Pages { .. }));
    assert_eq!(one.windows[0].close, None);

    let two = with_letter(PHONE);
    let covered = picture(&two, PHONE, &M);
    assert_eq!(seen(&two, PHONE), [[Letter(1)]]);
    assert_eq!(covered.lines[0].drawn, Drawn::Waits(Side::First));
    assert!(matches!(covered.lines[0].line, Between::Windows { .. }));
    let names: Vec<At> = covered.windows[0].names.iter().map(|n| n.at).collect();
    assert_eq!(names, [At::Over, At::Focus], "Mail is grey");

    let three = pulled(&two, PHONE, 0, Pull::Round);
    assert_eq!(seen(&three, PHONE), [[Todo(0)], [Letter(1)]]);
    // "Mail" over the letter shows the list around it, in that window.
    assert_eq!(
        go(&two, Letter(1), Mail, PHONE).around(&Letter(1)),
        [Mail, Letter(1)]
    );
}

/// Pictures 5 to 7.
#[test]
fn beside_home_a_third_window_covers_the_one_left_longest_ago() {
    assert_eq!(seen(&todo(), WIDE), [[Todos, Todo(0)]]);
    let six = with_letter(WIDE);
    assert_eq!(seen(&six, WIDE), [vec![Todos, Todo(0)], vec![Letter(1)]]);
    let lines = picture(&six, WIDE, &M).lines;
    assert!(
        lines.iter().any(|l| l.axis == tiles::Axis::Down),
        "the list stands above"
    );
    let seven = go(&six, Todo(0), Ask, WIDE);
    assert_eq!(seen(&seven, WIDE), [vec![Todos, Todo(0)], vec![Ask]]);
    assert_eq!(picture(&seven, WIDE, &M).out, [Letter(1)]);
}

/// Picture 8.
#[test]
fn a_todo_taken_out_stands_beside_its_list() {
    let eight = take_out(&todo(), Todo(0), WIDE);
    assert_eq!(seen(&eight, WIDE), [[Todos], [Todo(0)]]);
    // Its name in the path leads where it stands.
    assert_eq!(*go(&eight, Todo(0), Todos, WIDE).focused(), Todos);
    assert_eq!(close(&eight, Todo(0)).around(&Todos), [Todos, Todo(0)]);
    // Another todo pressed in the list opens there.
    assert_eq!(
        go(&eight, Todos, Todo(1), WIDE).around(&Todos),
        [Todos, Todo(1)]
    );
}

/// A press that passes a page of another window moves that window, or the page would stand twice.
#[test]
fn a_press_over_another_window_moves_the_window_between() {
    let step = take_out(&go(&todo(), Todo(0), Step(0), WIDE), Step(0), WIDE);
    let two = close(&take_out(&step, Todo(0), WIDE), Todos);
    assert_eq!(two.around(&Step(0)), [Step(0)]);
    let up = go(&two, Step(0), Todos, WIDE);
    assert_eq!(up.around(&Todos), [Todos, Todo(0), Part(0)]);
    assert_eq!(up.around(&Step(0)), [Step(0)]);
}

/// Picture 9: the right half has one window above the other, and is then dragged wider than high.
#[test]
fn a_drag_turns_no_window() {
    let tall = size(1228, 860);
    let d = go(&go(&todo(), Todo(0), Letter(1), tall), Letter(1), Ask, tall);
    let windows = |d: &Desk| {
        let lines = picture(d, tall, &M).lines.into_iter();
        let own = lines.filter(|l| matches!(l.line, Between::Windows { .. }));
        own.map(|l| l.axis).collect::<Vec<_>>()
    };
    assert_eq!(windows(&d), [tiles::Axis::Across, tiles::Axis::Down]);
    let line = line_windows(&d, tall);
    let dragged = pulled(&d, tall, line, Pull::To(Px(260)));
    assert_eq!(windows(&dragged), windows(&d));
}

/// Law 4: the mentioned list remembers that you were in it, so it opens there from Home.
#[test]
fn a_mention_of_a_list_then_close_leaves_that_you_were_in_the_list() {
    let mail = open(&open(&todo(), Letter(1), WIDE), Todos, WIDE);
    let mail = close(&mail, Letter(1));
    assert_eq!(*open(&mail, Mail, WIDE).focused(), Letter(1));
    let back = close(&go(&mail, Todos, Mail, WIDE), Mail);
    assert_eq!(forest(&back), forest(&mail));
    assert_ne!(back, mail);
    assert_eq!(*open(&back, Mail, WIDE).focused(), Mail);
}

/// Law 4: `Take out` lets go the window left longest ago when seven wait, and × brings none back.
#[test]
fn take_out_then_close_does_not_bring_back_what_the_eighth_let_go() {
    let mut d = Desktop::new(&Ask);
    for n in 0..7 {
        d = go(&d, *d.focused(), Letter(n), PHONE);
    }
    d = open(&d, Todo(0), PHONE);
    assert_eq!(d.windows().count(), 8);
    let named = spot(&d, &Todo(0), PHONE, &M).room;
    let Room::LetsGo(goes) = named else {
        panic!("seven wait, and one more opens")
    };
    let out = take_out(&d, Todo(0), PHONE);
    assert_eq!(out.windows().count(), 8);
    assert_eq!(out.around(&goes), []);
    assert_eq!(close(&out, Todo(0)).around(&goes), []);
    // On a wide desktop some are in sight, and nothing goes.
    let wide = spot(&d, &Todo(0), size(5000, 3000), &M).room;
    assert_eq!(wide, Room::Enough);
}

/// Law 5: ↓ in a window that was taken out moves the mark of the list and leaves its window.
#[test]
fn a_turn_moves_the_pointer_of_the_list_in_another_window() {
    let out = take_out(&todo(), Todo(0), WIDE);
    let next = turn(&out, Todo(0), Todo(1));
    assert_eq!(next.around(&Todo(1)), [Todo(1)]);
    assert_eq!(next.around(&Todos), [Todos]);
    assert_eq!(close(&next, Todo(1)).around(&Todos), [Todos, Todo(1)]);
    // The list had opened another thing since: it keeps that.
    let other = go(&out, Todos, Todo(2), WIDE);
    let next = turn(&other, Todo(0), Todo(1));
    assert_eq!(next.around(&Todos), [Todos, Todo(2)]);
    // Onto a page that stands it does nothing.
    assert_eq!(turn(&other, Todo(0), Todo(2)), other);
}

/// Law 5: a window that goes gives its page back to the list.
#[test]
fn a_window_that_goes_changes_the_window_of_its_list() {
    let out = take_out(&todo(), Todo(0), WIDE);
    assert_eq!(out.around(&Todos), [Todos]);
    assert_eq!(close(&out, Todo(0)).around(&Todos), [Todos, Todo(0)]);
}

/// Law 8: the line between two kinds of page moves in every window that shows them.
#[test]
fn a_line_between_pages_moves_wherever_its_kinds_stand() {
    let wide = size(2400, 771);
    let mail = open(&todo(), Letter(1), wide);
    let part = go(&mail, Todo(0), Part(0), wide);
    let two = take_out(&part, Part(0), wide);
    let across = |d: &Desk| {
        let lines = picture(d, wide, &M).lines.into_iter();
        let own = lines.filter(|l| matches!(l.line, Between::Pages { .. }));
        own.map(|l| l.at).collect::<Vec<_>>()
    };
    let before = across(&two);
    assert!(before.len() > 1);
    let first = line_pages(&two, wide);
    let after = across(&pulled(&two, wide, first, Pull::On));
    // Todos and mail are lists of two kinds, so only the first moved.
    assert_ne!(after[0], before[0]);
    assert_eq!(after[1..], before[1..]);
}

/// Law 8b: a line dragged and dragged back is put, so on a phone it shows both sides.
#[test]
fn a_line_dragged_back_is_no_longer_free() {
    let d = with_letter(WIDE);
    let k = line_windows(&d, WIDE);
    let there = pulled(&d, WIDE, k, Pull::To(Px(420)));
    let k = line_windows(&there, WIDE);
    let back = pulled(&there, WIDE, k, Pull::To(Px(614)));
    assert_eq!(picture(&back, WIDE, &M), picture(&d, WIDE, &M));
    assert_eq!(seen(&d, PHONE), [[Letter(1)]]);
    assert_eq!(seen(&back, PHONE), [[Todo(0)], [Letter(1)]]);
}

/// Law 8b: a push to the edge changes the order of focus.
#[test]
fn a_push_to_the_edge_moves_the_focus_that_was_pushed_away() {
    let d = with_letter(WIDE);
    let k = line_windows(&d, WIDE);
    assert_eq!(
        *pulled(&d, WIDE, k, Pull::Off(Side::First)).focused(),
        Letter(1)
    );
    let away = pulled(&d, WIDE, k, Pull::Off(Side::Second));
    assert_eq!(*away.focused(), Todo(0));
    assert_eq!(picture(&away, WIDE, &M).out, [Letter(1)]);
}

/// Law 9: both windows of a pair move when the one beside them goes, and turn.
#[test]
fn a_window_that_goes_moves_and_turns_the_pair_beside_it() {
    let tall = size(1228, 860);
    let d = go(&go(&todo(), Todo(0), Letter(1), tall), Letter(1), Ask, tall);
    let rects = |d: &Desk| {
        let windows = picture(d, tall, &M).windows.into_iter();
        windows.map(|w| w.rect).collect::<Vec<_>>()
    };
    let (three, two) = (rects(&d), rects(&close(&d, Todo(0))));
    assert_eq!(three[1].x, three[2].x, "one above the other");
    assert_eq!(two[0].y, two[1].y, "side by side");
}

/// Two windows opened on a phone stand side by side where there is room.
#[test]
fn what_opened_on_a_phone_stands_side_by_side_on_a_wide_desktop() {
    assert_eq!(seen(&with_letter(PHONE), WIDE).len(), 2);
}

/// "Fill" and "Show list": the list's line at its end, and in the middle again.
#[test]
fn a_page_fills_its_window_and_the_list_comes_back() {
    let line = |d: &Desk| picture(d, WIDE, &M).lines[0].clone();
    let filled = pulled(&todo(), WIDE, 0, Pull::Off(Side::First));
    assert_eq!(seen(&filled, WIDE), [[Todo(0)]]);
    assert_eq!(line(&filled).drawn, Drawn::Waits(Side::First));
    assert_eq!(line(&filled).pulled(Pull::Off(Side::First)), None);
    // It is said of the kinds, so the next todo fills its window too.
    assert_eq!(seen(&turn(&filled, Todo(0), Todo(1)), WIDE), [[Todo(1)]]);
    assert_eq!(
        seen(&pulled(&filled, WIDE, 0, Pull::Round), WIDE),
        [[Todos, Todo(0)]]
    );
}

/// A deleted page: a window that began at it goes, one that showed it shows the list, and the only
/// window stays.
#[test]
fn what_is_gone_leaves_its_list() {
    let gone = |d: &Desk| act(d.clone(), Act::Gone(Todo(0)));
    assert_eq!(gone(&todo()), Desktop::new(&Todos));
    let out = gone(&take_out(&todo(), Todo(0), WIDE));
    assert_eq!(out, Desktop::new(&Todos));
    let part = close(&take_out(&todo(), Todo(0), WIDE), Todos);
    assert_eq!(
        gone(&go(&part, Todo(0), Part(0), WIDE)),
        Desktop::new(&Todos)
    );
}

/// `‹` closes a window that begins at a thing, shows the list of the only one, and ends at Home.
#[test]
fn up_is_one_level() {
    let shows = |d: &Desk| match up(d) {
        Up::Home => None,
        Up::Does { act: did, shows } => Some((act(d.clone(), did), shows)),
    };
    let (back, page) = shows(&with_letter(PHONE)).expect("not at a root");
    assert_eq!((&back, page), (&todo(), Todo(0)));
    let (list, page) = shows(&back).expect("not at a root");
    assert_eq!((list.around(&Todos), page), (vec![Todos, Todo(0)], Todos));
    assert_eq!(up(&list), Up::Home);
    // Only the letter's window is left: it shows its list.
    let letter = close(&with_letter(PHONE), Todo(0));
    let (mail, page) = shows(&letter).expect("not at a root");
    assert_eq!((mail.around(&Mail), page), (vec![Mail, Letter(1)], Mail));
}

/// The note's table of what Back does.
#[test]
fn a_step_is_what_comes_or_goes_in_sight() {
    let enters = |did: Act<Pg>, before: Option<&Desk>, from: &Desk, size: Size| {
        let to = act(from.clone(), did.clone());
        entry(&did, before, from, &to, size, &M)
    };
    let near = |d: &Desk, from: Pg, size: Size| spot(d, &from, size, &M);
    let mention = |d: &Desk, from: Pg, to: Pg, size: Size| Act::Go {
        from,
        to,
        spot: near(d, from, size),
    };
    let start = todo();
    let letter = with_letter(WIDE);
    // A mention, and Take out, also where every page was in sight before.
    assert_eq!(
        enters(
            mention(&start, Todo(0), Letter(1), WIDE),
            None,
            &start,
            WIDE
        ),
        Entry::Push
    );
    let out = Act::TakeOut {
        page: Todo(0),
        spot: near(&start, Todo(0), WIDE),
    };
    assert_eq!(enters(out, None, &start, WIDE), Entry::Push);
    // × to what the entry before shows, and to anything else.
    let back = Act::Close(Letter(1));
    assert_eq!(
        enters(back.clone(), Some(&start), &letter, WIDE),
        Entry::Back
    );
    assert_eq!(enters(back, None, &letter, WIDE), Entry::Push);
    assert_eq!(
        enters(Act::Close(Todo(0)), Some(&start), &letter, WIDE),
        Entry::Push
    );
    // A name in the path: a step on a phone, and none where both are in sight.
    let up = |size| mention(&start, Todo(0), Todos, size);
    assert_eq!(enters(up(PHONE), None, &start, PHONE), Entry::Push);
    assert_eq!(enters(up(WIDE), None, &start, WIDE), Entry::Replace);
    let list = Desktop::new(&Todos);
    assert_eq!(enters(up(PHONE), Some(&list), &start, PHONE), Entry::Back);
    // ↓ and a line are no steps, though a page or a window goes.
    let next = Act::Turn {
        from: Todo(0),
        to: Todo(1),
    };
    assert_eq!(enters(next, None, &start, PHONE), Entry::Replace);
    let push = picture(&start, WIDE, &M).lines[0].pulled(Pull::Off(Side::First));
    assert_eq!(
        enters(push.expect("it moves"), None, &start, WIDE),
        Entry::Replace
    );
    // The third press of the note's phone: the todo, its letter, and the todo the letter names.
    let named = |size| mention(&letter, Letter(1), Todo(0), size);
    assert_eq!(
        enters(named(PHONE), Some(&start), &letter, PHONE),
        Entry::Push
    );
    assert_eq!(
        enters(named(WIDE), Some(&start), &letter, WIDE),
        Entry::Replace
    );
}

/// The address of picture 6, and a bare page.
#[test]
fn an_address_is_a_page_or_a_desktop() {
    let d = with_letter(WIDE);
    let todo_0 = "_2Ftodo_2F0_3Fat_3Dnoon_26by_3Da_5Fb_2Ec_2Dd";
    let address = format!("/letter/m1~l~0.1.0.{todo_0}~1.0.0");
    assert_eq!(print(&d), address);
    assert_eq!(parse("/letter/m1", &d), Some(Asked::Page(Letter(1))));
    assert_eq!(parse("/nowhere~0.0.0", &d), None);
    // An old tree, a window outside its chain, one page twice, and a missing window.
    for tree in [
        "~row-1-2",
        "~0.4.0",
        "~l~0.0.0~1.0.0",
        "~l~1.0.0",
        "~0.0.0~1.0.0",
        "~00.0.0",
        "~",
    ] {
        let address = format!("/letter/m1{tree}");
        assert_eq!(parse(&address, &d), Some(Asked::Page(Letter(1))), "{tree}");
    }
}

/// Where lines stand comes from the desktop that is there.
#[test]
fn an_address_keeps_the_places_of_the_present_lines() {
    let d = with_letter(WIDE);
    let k = line_windows(&d, WIDE);
    let put = pulled(&d, WIDE, k, Pull::Start);
    assert_eq!(parse(&print(&d), &put), Some(Asked::Desktop(put.clone())));
    assert_eq!(parse(&print(&put), &d), Some(Asked::Desktop(d.clone())));
    // Back over a window that was closed: its line is free again.
    let line = |asked: Option<Asked<Pg>>| match asked {
        Some(Asked::Desktop(d)) => kept(&d)["tree"]["Split"]["line"].clone(),
        asked => panic!("{asked:?}"),
    };
    assert_eq!(line(parse(&print(&put), &close(&put, Letter(1)))), "Free");
}

/// Where a new window stands: beside where both halves have room, else over the window left longest
/// ago of those in sight, else over the only one.
#[test]
fn a_new_window_stands_where_there_is_room() {
    let start = spot(&todo(), &Todo(0), WIDE, &M);
    assert_eq!((start.half, start.line), (Todo(0), Line::Free));
    let phone = spot(&todo(), &Todo(0), PHONE, &M);
    assert_eq!((phone.half, phone.line), (Todo(0), Line::Free));
    let third = spot(&with_letter(WIDE), &Todo(0), WIDE, &M);
    assert_eq!((third.half, third.line), (Letter(1), Line::End));
}
