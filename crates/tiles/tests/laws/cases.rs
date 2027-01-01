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

/// Law 4: a todo taken out from its list remembers that you were in it, and not in its part.
#[test]
fn take_out_from_above_then_close_leaves_that_you_were_in_the_page() {
    let part = go(&todo(), Todo(0), Part(0), WIDE);
    let list = go(&part, Part(0), Todos, WIDE);
    let back = close(&take_out(&list, Todo(0), WIDE), Todo(0));
    assert_eq!(forest(&back), forest(&list));
    assert_ne!(back, list);
}

/// Law 5: the window that the eighth lets go gives its page back too.
#[test]
fn what_the_eighth_lets_go_is_under_its_list_again() {
    let out = go(&take_out(&todo(), Todo(0), PHONE), Todo(0), Todos, PHONE);
    let letters =
        |count: u8| (0..count).fold(out.clone(), |d, n| go(&d, *d.focused(), Letter(n), PHONE));
    assert_eq!(letters(6).around(&Todos), [Todos]);
    assert_eq!(letters(7).around(&Todos), [Todos, Todo(0)]);
    assert_eq!(letters(6).windows().count(), letters(7).windows().count());
}

/// Seven wait at most because of an opening. More that wait already are not let go for it.
#[test]
fn a_smaller_rectangle_makes_more_wait() {
    let large = size(6000, 4000);
    let d = (0..12).fold(Desktop::new(&Ask), |d, n| {
        go(&d, *d.focused(), Letter(n), large)
    });
    let waits = |d: &Desk| d.windows().count() - picture(d, PHONE, &M).windows.len();
    assert_eq!(waits(&d), 12);
    assert_eq!(waits(&open(&d, Todo(0), PHONE)), 12);
}

/// The 33rd window lets go the one left longest ago, although it is in sight.
#[test]
fn a_desktop_has_at_most_32_windows() {
    let huge = size(u32::MAX, u32::MAX);
    let many = |count| {
        (0..count).fold(Desktop::new(&Ask), |d, n| {
            go(&d, *d.focused(), Letter(n), huge)
        })
    };
    let full = many(31);
    assert_eq!(picture(&full, huge, &M).windows.len(), 32);
    let more = many(32);
    assert_eq!(more.windows().count(), 32);
    assert_eq!(more.check(), Ok(()));
    assert_eq!(more.around(&Ask), []);
}

/// Of eight windows the eighth lets go the one that a todo was taken out of. Its list remembers
/// that the focus went up to it first, as in a window that stays.
#[test]
fn a_window_let_go_by_what_was_taken_out_of_it_leaves_its_list_in_focus() {
    let after = |mentions: u8| {
        let letters = (0..mentions).map(Letter);
        let crowd = letters.fold(todo(), |d, to| go(&d, *d.focused(), to, PHONE));
        let out = take_out(&crowd, Todo(0), PHONE);
        let count = out.windows().count();
        let closed = act(close(&out, Todo(0)), Act::Close(Todos));
        (count, *open(&closed, Todos, PHONE).focused())
    };
    assert_eq!(after(6), (8, Todos));
    assert_eq!(after(7), (8, Todos));
}

/// Law 8: of four pages, the line between the last two stands still while the first is dragged.
#[test]
fn a_drag_leaves_the_line_two_pages_away_where_it_is() {
    let wide = size(2429, 200);
    let d = Desktop::new(&Step(0));
    let at = |d: &Desk| {
        let lines = picture(d, wide, &M).lines;
        lines.iter().map(|l| l.at.0).collect::<Vec<_>>()
    };
    let before = at(&d);
    let after = at(&pulled(&d, wide, 0, Pull::End));
    assert_ne!(after[0], before[0]);
    assert!(before[1].abs_diff(after[1]) <= 1 && before[2].abs_diff(after[2]) <= 1);
}

/// Law 8: three pages at their least length, of which rounding takes a pixel. The line beside the
/// one that is dragged stands still.
#[test]
fn a_drag_leaves_a_page_a_pixel_under_its_least_length() {
    let wide = size(1921, 200);
    let lines = |d: &Desk| {
        let lines = picture(d, wide, &M).lines;
        lines.iter().map(|l| l.at.0).collect::<Vec<_>>()
    };
    let d = pulled(&Desktop::new(&Step(0)), wide, 1, Pull::End);
    let d = pulled(&d, wide, 0, Pull::End);
    let before = lines(&d);
    let after = lines(&pulled(&d, wide, 1, Pull::Start));
    assert!(before[0].abs_diff(after[0]) <= 1, "{before:?} {after:?}");
}

/// Law 8: the line between two kinds of page moves in every window that shows them.
#[test]
fn a_line_between_pages_moves_wherever_its_kinds_stand() {
    let wide = size(2400, 771);
    let first = take_out(&go(&todo(), Todo(0), Part(0), wide), Todo(0), wide);
    let second = go(&first, Todos, Todo(1), wide);
    let second = take_out(&go(&second, Todo(1), Part(1), wide), Todo(1), wide);
    let d = close(&second, Todos);
    assert_eq!(seen(&d, wide).len(), 2);
    let own = |d: &Desk| {
        let windows = picture(d, wide, &M).windows.into_iter();
        windows.map(|w| w.pages[0].rect.w).collect::<Vec<_>>()
    };
    let after = own(&pulled(&d, wide, line_pages(&d, wide), Pull::On));
    assert!(
        own(&d)
            .iter()
            .zip(&after)
            .all(|(before, after)| before != after)
    );
}

/// Law 8: a window that gets room shows its list beside the todo.
#[test]
fn a_drag_gives_a_window_room_for_more_pages() {
    let low = size(1228, 500);
    let d = with_letter(low);
    assert_eq!(seen(&d, low), [[Todo(0)], [Letter(1)]]);
    let after = pulled(&d, low, line_windows(&d, low), Pull::To(Px(950)));
    assert_eq!(seen(&after, low), [vec![Todos, Todo(0)], vec![Letter(1)]]);
}

/// Laws 8 and 8b: a side that gets room brings a window into sight, and a drag back leaves it there.
#[test]
fn a_drag_brings_a_window_into_sight_and_back_leaves_it() {
    let (low, wide) = (size(1228, 500), size(1600, 500));
    let d = go(&with_letter(wide), Letter(1), Ask, wide);
    assert_eq!(seen(&d, low), [[Todo(0)], [Ask]]);
    let there = pulled(&d, low, line_windows(&d, low), Pull::To(Px(450)));
    assert_eq!(seen(&there, low), [[Todo(0)], [Letter(1)], [Ask]]);
    let back = pulled(&there, low, line_windows(&there, low), Pull::To(Px(614)));
    assert_eq!(seen(&back, low), [[Todo(0)], [Letter(1)], [Ask]]);
}

/// The bar of a page that was pushed away takes nothing from a line further on.
#[test]
fn a_page_pushed_away_takes_no_other_with_it() {
    let low = size(2136, 200);
    let d = Desktop::new(&Step(0));
    assert_eq!(seen(&d, low), [[Todos, Todo(0), Part(0), Step(0)]]);
    let after = pulled(&d, low, line_pages(&d, low), Pull::Off(Side::First));
    assert_eq!(seen(&after, low), [[Todo(0), Part(0), Step(0)]]);
}

/// A line put at an end of its range leaves both pages in sight, also with a list that waits and has
/// no bar.
#[test]
fn a_line_at_the_end_of_its_range_hides_no_page() {
    let d = Desktop::new(&Step(0));
    assert_eq!(seen(&d, WIDE), [[Part(0), Step(0)]]);
    for pull in [Pull::Start, Pull::End] {
        let after = pulled(&d, WIDE, line_pages(&d, WIDE), pull);
        assert_eq!(seen(&after, WIDE), [[Part(0), Step(0)]], "{pull:?}");
    }
}

/// A drag let go near a notch ends on it, and any other where it was let go.
#[test]
fn a_line_settles_on_a_notch() {
    let d = with_letter(WIDE);
    let at = |x| {
        let after = pulled(&d, WIDE, line_windows(&d, WIDE), Pull::To(Px(x)));
        picture(&after, WIDE, &M).lines[line_windows(&after, WIDE)].at
    };
    assert_eq!([at(404), at(409), at(417)], [Px(409); 3]);
    assert_eq!([at(400), at(450)], [Px(400), Px(450)]);
}

/// Of two runs of as many pages, the one that reaches further below the focus.
#[test]
fn a_page_in_the_middle_stands_with_the_one_below_it() {
    let narrow = size(1120, 500);
    let part = go(&todo(), Todo(0), Part(0), narrow);
    let d = go(&part, Part(0), Todo(0), narrow);
    let above = go(&part, Part(0), Todos, narrow);
    assert_eq!(seen(&above, narrow), [[Todos, Todo(0)]]);
    assert_eq!(seen(&d, narrow), [[Todo(0), Part(0)]]);
}

/// An edge where a page and a window wait has the bar of the page, and that comes first.
#[test]
fn the_bar_of_a_page_is_before_the_one_of_a_window() {
    let two = go(&with_letter(PHONE), Letter(1), Mail, PHONE);
    let d = go(&two, Mail, Letter(1), PHONE);
    assert_eq!(seen(&d, PHONE), [[Letter(1)]]);
    assert_eq!(picture(&d, PHONE, &M).lines.len(), 1);
    assert_eq!(
        seen(&pulled(&d, PHONE, 0, Pull::Round), PHONE),
        [[Mail, Letter(1)]]
    );
}

/// Where both sides could not stand there is no bar.
#[test]
fn no_bar_where_nothing_can_be_pulled() {
    let small = size(200, 300);
    assert_eq!(seen(&with_letter(PHONE), small), [[Letter(1)]]);
    assert_eq!(picture(&with_letter(PHONE), small, &M).lines, []);
}

/// Law 9: a window at the front of a line at its end goes, and the other side comes in sight.
#[test]
fn a_window_that_goes_can_bring_the_other_side_of_a_line() {
    let todo = go(&with_letter(WIDE), Letter(1), Todo(0), WIDE);
    let d = go(&todo, Todo(0), Ask, WIDE);
    let pushed = pulled(&d, WIDE, line_windows(&d, WIDE), Pull::Off(Side::First));
    assert_eq!(seen(&pushed, WIDE), [[Ask]]);
    assert_eq!(seen(&close(&pushed, Ask), WIDE), [[Todos, Todo(0)]]);
}

/// `Put` gives a window half of another's place, on the side that was asked for.
#[test]
fn a_window_is_put_on_either_side() {
    let d = with_letter(WIDE);
    let put = |page, beside, side| {
        let after = act(d.clone(), Act::Put { page, beside, side });
        seen(&after, WIDE).concat()
    };
    assert_eq!(
        put(Todo(0), Letter(1), Side::First),
        [Todos, Todo(0), Letter(1)]
    );
    assert_eq!(
        put(Todo(0), Letter(1), Side::Second),
        [Letter(1), Todos, Todo(0)]
    );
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
    // A window that begins below it goes as well, and one that is not open is gone too.
    let step = take_out(&Desktop::new(&Step(0)), Step(0), WIDE);
    assert_eq!(
        gone(&close(&open(&step, Ask, WIDE), Part(0))),
        Desktop::new(&Ask)
    );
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
    // The same focus, with another window beside it, is not what the entry before shows.
    let other = with_letter(WIDE);
    let three = go(&other, Letter(1), Ask, WIDE);
    let back = Act::Close(Ask);
    assert_eq!(
        enters(back.clone(), Some(&other), &three, WIDE),
        Entry::Back
    );
    let alone = close(&other, Todo(0));
    assert_eq!(enters(back, Some(&alone), &three, WIDE), Entry::Push);
    assert_eq!(
        enters(Act::Gone(Letter(1)), Some(&start), &letter, WIDE),
        Entry::Back
    );
    // Home goes on, also to what the entry before shows.
    let opened = Act::Open {
        page: Todo(0),
        spot: near(&letter, Letter(1), PHONE),
    };
    let to = act(letter.clone(), opened.clone());
    assert_eq!(enters(opened, Some(&to), &letter, PHONE), Entry::Push);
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
    // A line elsewhere is where it was, after a window came beside it and after that one went.
    let more = go(&put, Letter(1), Ask, size(1600, 1000));
    assert_eq!(
        parse(&print(&put), &more),
        Some(Asked::Desktop(put.clone()))
    );
    let closed = close(&more, Ask);
    let again = match parse(&print(&more), &closed) {
        Some(Asked::Desktop(d)) => d,
        asked => panic!("{asked:?}"),
    };
    assert_eq!(forest(&again), forest(&more));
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
    // Of two others in sight, the one left longest ago.
    let tall = size(1228, 860);
    let three = go(&go(&todo(), Todo(0), Letter(1), tall), Letter(1), Ask, tall);
    let fourth = spot(&three, &Ask, tall, &M);
    assert_eq!((fourth.half, fourth.line), (Todo(0), Line::End));
}

/// Law 8: of four open pages, a tap on the bar of the first can show the last. The line that the tap
/// carries is put, so it asks for less, and the run that reaches further below the focus fits.
#[test]
fn a_tap_can_show_the_page_at_the_other_end_of_four() {
    let low = size(1450, 500);
    let d = go(&Desktop::new(&Step(0)), Step(0), Todo(0), low);
    assert_eq!(seen(&d, low), [[Todo(0), Part(0)]]);
    let after = pulled(&d, low, 0, Pull::Round);
    assert_eq!(seen(&after, low), [[Todo(0), Part(0), Step(0)]]);
}
