//! Worked cases, with their numbers.

use tiles::{
    Act, Arranged, At, Axis, Desk, Dir, Entry, Id, Leaf, Policy, Px, Rect, Saved, Stands, Tree,
    Viewport, act, arrange, entry, go, load, open, parse, print, stands,
};

use super::page::{Kind, MEASURES as M, Pg, pg};
use super::runs::{Sketch, bare};

fn at(w: u32, h: u32) -> Viewport {
    Viewport { w: Px(w), h: Px(h) }
}

fn rect(x: u32, y: u32, w: u32, h: u32) -> Rect {
    Rect {
        x: Px(x),
        y: Px(y),
        w: Px(w),
        h: Px(h),
    }
}

/// A pane of one path, each page as large as its number beside the others', focused on `at`.
fn path(pages: Vec<(u16, Pg)>, at: usize) -> Sketch {
    Sketch::Path(pages, at)
}

fn one(p: Pg) -> Sketch {
    path(vec![(1, p)], 0)
}

fn new(panes: Tree<Pg>) -> Desk<Pg> {
    let saved = Saved {
        panes,
        left: Vec::new(),
        habits: Vec::new(),
    };
    load(&saved, &bare(Policy::default())).expect("the case's desk is well formed")
}

fn id(t: &Desk<Pg>, p: &Pg) -> Id {
    let leaf = t.leaves().find(|l| l.page() == p);
    leaf.map(Leaf::id).expect("the page is on the desk")
}

fn tile(a: &Arranged<Pg>, p: &Pg) -> Option<Rect> {
    a.tiles.iter().find(|t| t.page == *p).map(|t| t.rect)
}

fn drawn(a: &Arranged<Pg>) -> Vec<Pg> {
    a.tiles.iter().map(|t| t.page.clone()).collect()
}

/// The rows of crumbs: where each pane or page stands, and the page it names.
fn crumbs(a: &Arranged<Pg>) -> Vec<Vec<(At, Pg)>> {
    let row = |r: &tiles::Row<Pg>| {
        let all = r.shown.iter().chain(&r.more);
        all.map(|c| (c.at, c.page.clone())).collect()
    };
    a.rows.iter().map(row).collect()
}

fn list() -> Pg {
    pg(Kind::List, 0)
}
fn todo() -> Pg {
    pg(Kind::Column, 0)
}
fn side() -> Pg {
    pg(Kind::Side, 0)
}

/// One path: the list, a todo twice as wide and a side page, focused on the todo.
fn three() -> Desk<Pg> {
    let pages = vec![(1, list()), (2, todo()), (1, side())];
    new(path(pages, 1).tree(Axis::Across))
}

#[test]
fn at_360_px_the_todo_is_drawn_alone_with_both_neighbours_as_crumbs() {
    let t = three();
    let a = arrange(&t, at(360, 740), &M);
    assert_eq!(drawn(&a), [todo()]);
    assert_eq!(tile(&a, &todo()), Some(rect(0, 44, 360, 696)));
    let row = [
        (At::Before, list()),
        (At::Drawn, todo()),
        (At::After, side()),
    ];
    assert_eq!(crumbs(&a), [row]);
    // Tapping the list's crumb focuses it, and closes nothing.
    let back = act(t.clone(), Act::Focus(id(&t, &list())));
    let row = [
        (At::Drawn, list()),
        (At::After, todo()),
        (At::After, side()),
    ];
    assert_eq!(crumbs(&arrange(&back, at(360, 740), &M)), [row]);
}

#[test]
fn at_900_px_the_todo_stacks_over_the_side_page() {
    let a = arrange(&three(), at(900, 800), &M);
    assert_eq!(a.tiles.len(), 2);
    assert_eq!(tile(&a, &todo()), Some(rect(0, 44, 900, 412)));
    assert_eq!(tile(&a, &side()), Some(rect(0, 480, 900, 320)));
    assert_eq!(crumbs(&a)[0].len(), 3);
}

#[test]
fn at_1440_px_all_three_are_drawn_and_the_side_page_is_clamped_to_its_least() {
    let a = arrange(&three(), at(1440, 800), &M);
    assert!(a.rows.is_empty());
    assert_eq!(tile(&a, &list()), Some(rect(0, 0, 348, 800)));
    assert_eq!(tile(&a, &todo()), Some(rect(372, 0, 692, 800)));
    assert_eq!(tile(&a, &side()), Some(rect(1088, 0, 352, 800)));
    assert_eq!(a.dividers.len(), 2);
}

#[test]
fn three_panes_stack_on_a_portrait_tablet_and_two_stand_across_on_a_landscape_phone() {
    let lists = [1, 2, 3].map(|n| pg(Kind::List, n));
    let [inbox, mail, todos] = lists.clone();
    let row = lists.map(|p| (1, one(p)));
    let t = new(Sketch::Row(row.into(), 1).tree(Axis::Down));
    let a = arrange(&t, at(800, 1236), &M);
    // The lines stand at 412 and 824, 12 px of each gap on either side.
    assert_eq!(tile(&a, &inbox), Some(rect(0, 0, 800, 400)));
    assert_eq!(tile(&a, &mail), Some(rect(0, 424, 800, 388)));
    assert_eq!(tile(&a, &todos), Some(rect(0, 836, 800, 400)));
    // Lower than one page is tall, the panes stand side by side all the same. The line is at two
    // thirds of the row, 493 px, and the last page's least width holds it at 408.
    let b = arrange(&t, at(740, 316), &M);
    assert_eq!(drawn(&b), [mail.clone(), todos.clone()]);
    assert_eq!(tile(&b, &mail), Some(rect(0, 44, 396, 272)));
    assert_eq!(tile(&b, &todos), Some(rect(420, 44, 320, 272)));
    let row = [(At::Before, inbox), (At::Drawn, mail), (At::Drawn, todos)];
    assert_eq!(crumbs(&b), [row]);
}

/// A todo opened from the first list in one pane, focused, and another list in a pane after it.
fn two() -> Desk<Pg> {
    let pages = vec![(1, list()), (1, todo())];
    let panes = vec![(2, path(pages, 1)), (1, one(pg(Kind::List, 1)))];
    new(Sketch::Row(panes, 0).tree(Axis::Across))
}

#[test]
fn the_panes_come_first_and_then_the_pages_in_each() {
    let other = pg(Kind::List, 1);
    let t = two();
    // The two panes fit with the todo alone in the first: 640 + 24 + 320 px. That pane names the
    // list it leaves out in a row of its own.
    let a = arrange(&t, at(1000, 600), &M);
    assert_eq!(drawn(&a), [todo(), other.clone()]);
    assert_eq!(crumbs(&a), [[(At::Before, list()), (At::Drawn, todo())]]);
    assert_eq!(a.rows[0].rect.w, Px(655));
    // All three fit from 320 + 24 + 640 + 24 + 320 px on.
    let b = arrange(&t, at(1328, 800), &M);
    assert_eq!(drawn(&b), [list(), todo(), other.clone()]);
    assert!(b.rows.is_empty());
    // On a phone one pane is drawn, and one row names every page of it and the other pane.
    let c = arrange(&t, at(412, 600), &M);
    assert_eq!(drawn(&c), [todo()]);
    let row = [
        (At::Before, list()),
        (At::Drawn, todo()),
        (At::After, other),
    ];
    assert_eq!(crumbs(&c), [row]);
}

#[test]
fn a_bare_address_is_its_pages_chain_in_one_pane() {
    let home = bare(Policy::default());
    let t = parse("0todo-(~*)", &home);
    assert_eq!(t.focused().page(), &todo());
    assert_eq!(print(&t), "0todo-(~*)");
    let phone = arrange(&t, at(360, 740), &M);
    assert_eq!(
        crumbs(&phone),
        [[(At::Before, list()), (At::Drawn, todo())]]
    );
    assert_eq!(arrange(&t, at(1440, 800), &M).tiles.len(), 2);
    // An address that names no page leaves the desk as it is.
    assert_eq!(parse("nowhere", &t), t);
    assert_eq!(go("nowhere", &t), t);
}

#[test]
fn an_address_says_which_pages_are_in_which_pane() {
    let t = act(two(), Act::Link(side()));
    assert_eq!(
        print(&t),
        "side'0,^|!:~|(>(list%2F0,0todo%2D%28%7E%2A%29,*),list%2F1)"
    );
    let t = open(t, &pg(Kind::List, 1));
    assert_eq!(
        print(&t),
        "list/1~|(>(list%2F0,0todo%2D%28%7E%2A%29,'side%270%2C%5E%7C%21%3A),*)"
    );
}

/// A link to an application from outside every page opens it; one to any other page is a link from
/// the page in focus.
#[test]
fn a_press_outside_every_page_opens_an_application() {
    let t = two();
    let opened = go("list/2", &t);
    assert_eq!(opened, open(t.clone(), &pg(Kind::List, 2)));
    assert_eq!(opened.left().len(), 1);
    let linked = go("side'0,^|!:", &t);
    // A side page nothing opens is an application too.
    assert_eq!(linked, open(t.clone(), &side()));
    let linked = go("deck 1%", &t);
    assert_eq!(linked, act(t, Act::Link(pg(Kind::Slide, 1))));
}

/// The journey: an item, its message in another application, and the talk about it, each in the
/// path of the item, also where the message is open in a pane of its own.
#[test]
fn a_path_goes_through_applications_and_back_leads_home() {
    let (item, message, talk) = (pg(Kind::Column, 1), pg(Kind::List, 1), pg(Kind::Slide, 1));
    let home = bare(Policy::default());
    let alone = act(home, Act::Link(item.clone()));
    let beside = act(alone.clone(), Act::Beside(message.clone()));
    let beside = open(beside, &item);
    for start in [alone, beside] {
        let panes = start.panes().paths().len();
        let one = act(start.clone(), Act::Link(message.clone()));
        let two = act(one.clone(), Act::Link(talk.clone()));
        let pages = two.panes().path().pages().into_iter();
        let pages: Vec<Pg> = pages.map(|l| l.page().clone()).collect();
        assert_eq!(pages, [list(), item.clone(), message.clone(), talk.clone()]);
        assert_eq!(two.panes().paths().len(), panes);
        let back = parse(&print(&one), &two);
        assert_eq!(back.focused().page(), &message);
        let back = parse(&print(&start), &back);
        assert_eq!(back.focused().page(), &item);
        assert_eq!(print(&back), print(&start));
    }
}

/// A slide deck on the same module: the presenter's three tiles, and the audience's one.
#[test]
fn a_slide_deck_arranges_its_presenter_and_its_audience() {
    let (slide, notes, next) = (pg(Kind::Slide, 0), pg(Kind::List, 0), pg(Kind::List, 1));
    let column = Sketch::Row(vec![(1, one(notes.clone())), (1, one(next.clone()))], 0);
    let deck = Sketch::Row(vec![(2, one(slide.clone())), (1, column)], 0);
    let a = arrange(&new(deck.tree(Axis::Across)), at(1920, 1080), &M);
    assert!(a.rows.is_empty());
    assert_eq!(a.dividers.len(), 2);
    assert_eq!(a.tiles[0].rect, rect(0, 0, 1268, 1080));
    assert_eq!(a.tiles[0].fill, rect(0, 183, 1268, 713));
    assert_eq!(tile(&a, &notes), Some(rect(1292, 0, 628, 528)));
    assert_eq!(tile(&a, &next), Some(rect(1292, 552, 628, 528)));

    let b = arrange(&new(one(slide).tree(Axis::Across)), at(1600, 1200), &M);
    assert!(b.rows.is_empty() && b.dividers.is_empty());
    assert_eq!(b.tiles[0].rect, rect(0, 0, 1600, 1200));
    assert_eq!(b.tiles[0].fill, rect(0, 150, 1600, 900));
}

/// A pane drawn alone on a phone with another behind it: moving it changes only the place of a pane,
/// so the history reads its entry again, and a focus on the other pushes.
#[test]
fn a_move_of_a_drawn_pane_is_the_entry_read_again() {
    let panes = [0, 1].map(|n| (1, one(pg(Kind::List, n))));
    let from = new(Sketch::Row(panes.into(), 0).tree(Axis::Across));
    let phone = at(360, 600);
    let moved = act(from.clone(), Act::Move(Dir::Right));
    assert_ne!(moved, from);
    assert_eq!(moved.focused(), from.focused());
    assert_eq!(entry(&from, &moved, phone, &M), Entry::Replace);
    let other = open(from.clone(), &pg(Kind::List, 1));
    assert_eq!(entry(&from, &other, phone, &M), Entry::Push);
}

#[test]
fn an_application_says_what_a_press_of_its_name_does() {
    let t = two();
    let says = |n, at| stands(&t, &pg(Kind::List, n), at, &M);
    let (phone, wide) = (at(412, 600), at(1440, 800));
    assert_eq!(
        [says(0, phone), says(1, phone)],
        [Stands::Focused, Stands::Behind]
    );
    assert_eq!(
        [says(0, wide), says(1, wide)],
        [Stands::Focused, Stands::Drawn]
    );
    // A third pane fits the wide screen beside the todo: 640 + 24 + 320 + 24 + 320 px.
    assert_eq!(
        [says(2, phone), says(2, wide)],
        [Stands::Away, Stands::Fits]
    );
}
