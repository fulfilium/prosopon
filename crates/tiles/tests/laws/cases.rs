//! The design note's worked cases (§2, §5 and §8), with its numbers.

use tiles::{
    Act, Address, Arranged, At, Axis, Id, Leaf, Policy, Px, Rect, Tabs, Tiles, Tree, Viewport, act,
    arrange, follow, parse, print,
};

use super::page::{Kind, MEASURES as M, Pg, pg};
use super::runs::{Sketch, tabs};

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

fn leaf(p: Pg) -> Sketch {
    Sketch::Leaf(p)
}

/// A row across, each pane as large as its number beside the others', focused on `at`.
fn across(panes: Vec<(u16, Sketch)>, at: usize) -> Tree<Pg> {
    Sketch::Row(panes, at).tree(Axis::Across)
}

/// Eight workspaces, the first of which is `first`; the others are lists.
fn root(first: Tree<Pg>) -> Tabs<Tree<Pg>> {
    let lists = (1..8).map(|n| Tree::Leaf(pg(Kind::List, n)));
    tabs(std::iter::once(first).chain(lists).collect(), |_| 0)
}

fn id(t: &Tiles<Pg>, p: &Pg) -> Id {
    t.root()
        .iter()
        .flat_map(Tree::leaves)
        .find(|l| l.page() == p)
        .map(Leaf::id)
        .expect("the page is in the tree")
}

fn tile(a: &Arranged<Pg>, id: Id) -> Option<Rect> {
    a.tiles.iter().find(|t| t.id == id).map(|t| t.rect)
}

fn new(home: Tabs<Tree<Pg>>) -> Tiles<Pg> {
    Tiles::new(home, Policy::default()).expect("the case's home is well formed")
}

/// The root's row: the bar.
fn bar(a: &Arranged<Pg>) -> &tiles::Row<Pg> {
    a.rows
        .iter()
        .find(|r| r.node.is_empty())
        .expect("the root draws its row")
}

/// The rows below the root's, as crumbs: where each child stands, and the leaf it names.
fn crumbs(a: &Arranged<Pg>) -> Vec<Vec<(At, Id)>> {
    a.rows
        .iter()
        .filter(|r| !r.node.is_empty())
        .map(|r| {
            r.shown
                .iter()
                .chain(&r.more)
                .map(|c| (c.at, c.to))
                .collect()
        })
        .collect()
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

/// The Todos workspace: the list, a todo twice as wide and the pinned side page, focused on the
/// todo.
fn three() -> Tiles<Pg> {
    let panes = vec![(1, leaf(list())), (2, leaf(todo())), (1, leaf(side()))];
    new(root(across(panes, 1)))
}

#[test]
fn at_360_px_the_todo_is_drawn_alone_with_both_neighbours_as_crumbs() {
    let t = three();
    let a = arrange(&t, at(360, 740), &M);
    assert_eq!(a.tiles.len(), 1);
    assert_eq!(tile(&a, id(&t, &todo())), Some(rect(0, 44, 360, 652)));
    assert_eq!(
        crumbs(&a),
        vec![vec![
            (At::Before, id(&t, &list())),
            (At::Drawn, id(&t, &todo())),
            (At::After, id(&t, &side()))
        ]]
    );
    // The bar: at the foot, four destinations and the overflow.
    assert_eq!(bar(&a).rect, rect(0, 696, 360, 44));
    assert_eq!((bar(&a).shown.len(), bar(&a).more.len()), (4, 4));
    // Tapping the list's crumb focuses it, and the row then names the todo after it.
    let back = act(t.clone(), Act::Focus(id(&t, &list())));
    let b = arrange(&back, at(360, 740), &M);
    assert_eq!(
        crumbs(&b),
        vec![vec![
            (At::Drawn, id(&t, &list())),
            (At::After, id(&t, &todo())),
            (At::After, id(&t, &side()))
        ]]
    );
}

#[test]
fn at_900_px_the_todo_stacks_over_the_side_page() {
    let t = three();
    let a = arrange(&t, at(900, 800), &M);
    assert_eq!(a.tiles.len(), 2);
    assert_eq!(tile(&a, id(&t, &todo())), Some(rect(0, 44, 900, 368)));
    assert_eq!(tile(&a, id(&t, &side())), Some(rect(0, 436, 900, 320)));
    assert_eq!(crumbs(&a)[0].len(), 3);
}

#[test]
fn at_1440_px_all_three_are_drawn_and_the_side_page_is_clamped_to_its_least() {
    let t = three();
    let a = arrange(&t, at(1440, 800), &M);
    assert_eq!(a.rows.len(), 1, "the bar alone: the Todos row is empty");
    assert_eq!(bar(&a).rect, rect(0, 0, 1440, 44));
    assert_eq!(bar(&a).shown.len(), 8);
    assert_eq!(tile(&a, id(&t, &list())), Some(rect(0, 44, 348, 756)));
    assert_eq!(tile(&a, id(&t, &todo())), Some(rect(372, 44, 692, 756)));
    assert_eq!(tile(&a, id(&t, &side())), Some(rect(1088, 44, 352, 756)));
    assert_eq!(a.dividers.len(), 2);
}

/// Three lists one above the other, made with `Below`, focused on the middle one.
fn stacked() -> (Tiles<Pg>, [Pg; 3]) {
    let [inbox, mail, todos] = [pg(Kind::List, 10), pg(Kind::List, 11), pg(Kind::List, 12)];
    let lists = [&inbox, &mail, &todos].map(|p| (1, leaf(p.clone())));
    let ws = Sketch::Row(lists.into(), 1).tree(Axis::Down);
    (new(root(ws)), [inbox, mail, todos])
}

#[test]
fn three_lists_stack_on_a_portrait_tablet_and_stand_two_across_on_a_landscape_phone() {
    let (t, [inbox, mail, todos]) = stacked();
    let a = arrange(&t, at(800, 1280), &M);
    // 1,280 less the bar (44) leaves 1,236: the lines stand at 412 and 824, 12 px of each gap on
    // either side.
    assert_eq!(tile(&a, id(&t, &inbox)), Some(rect(0, 0, 800, 400)));
    assert_eq!(tile(&a, id(&t, &mail)), Some(rect(0, 424, 800, 388)));
    assert_eq!(tile(&a, id(&t, &todos)), Some(rect(0, 836, 800, 400)));
    let b = arrange(&t, at(740, 360), &M);
    // Lower than one page is tall, the pages stand side by side all the same. The line is at two
    // thirds of the row, 493 px, and the last page's least width holds it at 408.
    assert_eq!(b.tiles.len(), 2);
    assert_eq!(tile(&b, id(&t, &mail)), Some(rect(0, 44, 396, 272)));
    assert_eq!(tile(&b, id(&t, &todos)), Some(rect(420, 44, 320, 272)));
    assert_eq!(
        crumbs(&b),
        vec![vec![
            (At::Before, id(&t, &inbox)),
            (At::Drawn, id(&t, &mail)),
            (At::Drawn, id(&t, &todos))
        ]]
    );
}

#[test]
fn a_split_down_inside_a_split_across() {
    let message = pg(Kind::Column, 1);
    let down = Sketch::Row(vec![(1, leaf(todo())), (1, leaf(message.clone()))], 0);
    let t = new(root(across(vec![(1, leaf(list())), (2, down)], 1)));
    let a = arrange(&t, at(900, 800), &M);
    // The line is half of the way down the desk's 756 px, and the row of crumbs is above it.
    assert_eq!(tile(&a, id(&t, &todo())), Some(rect(0, 44, 900, 322)));
    assert_eq!(tile(&a, id(&t, &message)), Some(rect(0, 390, 900, 366)));
    assert_eq!(tile(&a, id(&t, &list())), None);
    assert_eq!(
        crumbs(&a),
        vec![vec![
            (At::Before, id(&t, &list())),
            (At::Drawn, id(&t, &todo()))
        ]]
    );
    let b = arrange(&t, at(1440, 800), &M);
    assert_eq!(tile(&b, id(&t, &list())), Some(rect(0, 44, 468, 756)));
    assert_eq!(tile(&b, id(&t, &todo())), Some(rect(492, 44, 948, 366)));
    assert_eq!(tile(&b, id(&t, &message)), Some(rect(492, 434, 948, 366)));
}

/// The home: eight workspaces of one list each.
fn home() -> Tiles<Pg> {
    new(root(Tree::Leaf(list())))
}

#[test]
fn a_bare_address_is_the_home_with_its_page_opened_from_it() {
    let t = parse(&todo().print(), &home());
    assert_eq!(t.root().index(), 0);
    assert_eq!(t.focused().page(), &todo());
    assert_eq!(print(&t), todo().print());
    let phone = arrange(&t, at(360, 740), &M);
    assert_eq!(
        crumbs(&phone),
        vec![vec![
            (At::Before, id(&t, &list())),
            (At::Drawn, id(&t, &todo()))
        ]]
    );
    let desk = arrange(&t, at(1440, 800), &M);
    assert_eq!(desk.tiles.len(), 2);
    // A workspace's home prints as its page's address alone.
    let inbox = act(home(), Act::Focus(id(&home(), &pg(Kind::List, 3))));
    assert_eq!(print(&inbox), "list/3");
}

/// The leaves of the focused workspace, in order.
fn shown(t: &Tiles<Pg>) -> Vec<Pg> {
    t.root()
        .focus
        .leaves()
        .into_iter()
        .map(|l| l.page().clone())
        .collect()
}

#[test]
fn an_open_from_a_page_on_the_chain_opens_the_rest_of_the_chain_first() {
    let slide = pg(Kind::Slide, 1);
    // From the list, the slide's todo opens beside it and the slide after: the tree its bare
    // address reads as.
    let opened = follow(home(), slide.clone());
    assert_eq!(
        shown(&opened),
        vec![list(), pg(Kind::Column, 1), slide.clone()]
    );
    assert_eq!(shown(&parse(&slide.print(), &home())), shown(&opened));
    assert_eq!(print(&opened), slide.print());
    // From another todo, which is on no chain of the slide's, the slide opens beside it.
    let other = follow(home(), pg(Kind::Column, 2));
    let from_todo = follow(other, slide.clone());
    assert_eq!(
        shown(&from_todo),
        vec![list(), pg(Kind::Column, 2), slide.clone()]
    );
    assert_ne!(print(&from_todo), slide.print());
}

#[test]
fn the_1440_px_tree_prints_with_its_other_workspaces_left_out() {
    let t = follow(home(), todo());
    let t = follow(t, side());
    let t = act(t.clone(), Act::Focus(id(&t, &todo())));
    assert_eq!(
        print(&t),
        "0todo-(~*)~|!(|(list%2F0,*,side%270%2C%5E%7C%21%3A),,,,,,,)"
    );
}

/// A slide deck on the same module: the presenter's three tiles, and the audience's one.
#[test]
fn a_slide_deck_arranges_its_presenter_and_its_audience() {
    let (slide, notes, next) = (pg(Kind::Slide, 0), pg(Kind::List, 0), pg(Kind::Slide, 1));
    let column = Sketch::Row(vec![(1, leaf(notes.clone())), (1, leaf(next.clone()))], 0);
    let deck = across(vec![(2, leaf(slide.clone())), (1, column)], 0);
    let presenter = new(Tabs::of(deck));
    let a = arrange(&presenter, at(1920, 1080), &M);
    assert!(a.rows.is_empty(), "a root of one child draws no row");
    assert_eq!(a.dividers.len(), 2);
    let placed = |p: &Pg| {
        a.tiles
            .iter()
            .find(|t| t.id == id(&presenter, p))
            .map(|t| (t.rect, t.fill))
            .expect("drawn")
    };
    assert_eq!(
        placed(&slide),
        (rect(0, 0, 1268, 1080), rect(0, 183, 1268, 713))
    );
    assert_eq!(
        placed(&notes),
        (rect(1292, 0, 628, 528), rect(1292, 0, 628, 528))
    );
    assert_eq!(
        placed(&next),
        (rect(1292, 552, 628, 528), rect(1292, 639, 628, 353))
    );

    let audience = new(Tabs::of(Tree::Leaf(slide.clone())));
    let b = arrange(&audience, at(1600, 1200), &M);
    assert!(b.rows.is_empty() && b.dividers.is_empty());
    assert_eq!(
        (b.tiles[0].rect, b.tiles[0].fill),
        (rect(0, 0, 1600, 1200), rect(0, 150, 1600, 900))
    );
}

/// A todo drawn alone on a phone with the list behind it: moving it before the list changes only
/// the place of a page, so the history reads its entry again, and a focus on the list pushes.
#[test]
fn a_move_of_a_drawn_page_is_the_entry_read_again() {
    let panes = vec![(1, leaf(list())), (2, leaf(todo()))];
    let from = new(root(across(panes, 1)));
    let phone = at(360, 640);
    let moved = act(from.clone(), Act::Move(tiles::Dir::Left));
    assert_eq!(moved.focused().page(), &todo());
    assert_eq!(
        tiles::entry(&from, &moved, phone, &M),
        tiles::Entry::Replace
    );
    let to_list = act(from.clone(), Act::Focus(id(&from, &list())));
    assert_eq!(tiles::entry(&from, &to_list, phone, &M), tiles::Entry::Push);
}
