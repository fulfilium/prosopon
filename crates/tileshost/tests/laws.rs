//! What the host's drawing promises whatever the pages: it draws every leaf of the tree exactly once, either as a
//! tile or as one behind, a crumb stands as Back only where a press on it goes back, and the shares a person set at a
//! divider outlast the pinned leaf docking and leaving.

use proptest::prelude::*;
use tiles::{
    Act, Axis, Fit, Measures, Node, Page, Part, Pin, Policy, Px, RootRow, Shape, Share, Tiles,
    Tree, Viewport, act,
};
use tileshost::{Dressed, Pinned, Shares, Stands, Way, draw};

#[derive(Debug, Clone, PartialEq, Eq)]
enum Pane {
    Notes,
    Note(u32),
    Outline,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Notes,
    Note,
    Outline,
}

impl Page for Pane {
    type Kind = Kind;

    fn kind(&self) -> Kind {
        match self {
            Pane::Notes => Kind::Notes,
            Pane::Note(_) => Kind::Note,
            Pane::Outline => Kind::Outline,
        }
    }

    fn shape(&self) -> Shape {
        Shape::Flows {
            least: Px(match self {
                Pane::Notes => 280,
                Pane::Note(_) => 560,
                Pane::Outline => 240,
            }),
        }
    }

    fn pin(&self) -> Pin {
        match self {
            Pane::Outline => Pin::Pinned,
            Pane::Notes | Pane::Note(_) => Pin::Free,
        }
    }

    fn share(&self) -> Share {
        match self {
            Pane::Note(_) => Share::TWO,
            Pane::Notes | Pane::Outline => Share::ONE,
        }
    }

    fn opens(&self) -> Shape {
        Pane::Note(0).shape()
    }
}

impl Dressed for Pane {
    type Leaf = String;

    fn leaf(&self) -> String {
        self.href()
    }

    fn href(&self) -> String {
        match self {
            Pane::Notes => "/".into(),
            Pane::Note(n) => format!("/note/{n}"),
            Pane::Outline => "/outline".into(),
        }
    }
}

const MEASURES: Measures = Measures {
    divider: Px(16),
    row: Px(40),
    crumb: Px(0),
    tall: Px(0),
    root_row: RootRow::Top,
};

fn start() -> Tiles<Pane> {
    let home = Node::of(
        Axis::Across,
        Fit::Never,
        Part::new(Share::ONE, Tree::Leaf(Pane::Notes)),
    );
    Tiles::new(home, Policy::default()).expect("one list is a well-formed home")
}

/// Two workspaces under a root that draws them as `fit` says.
fn two_workspaces(fit: Fit) -> Tiles<Pane> {
    let mut home = Node::of(
        Axis::Across,
        fit,
        Part::new(Share::ONE, Tree::Leaf(Pane::Notes)),
    );
    home.after
        .push(Part::new(Share::ONE, Tree::Leaf(Pane::Note(7))));
    Tiles::new(home, Policy::default()).expect("two pages are a well-formed home")
}

/// Two workspaces side by side where there is room, the first of them tabs, which keep their crumb row
/// while the other has the focus.
fn a_workspace_of_tabs() -> Tiles<Pane> {
    let mut tabs = Node::of(
        Axis::Across,
        Fit::Never,
        Part::new(Share::ONE, Tree::Leaf(Pane::Note(5))),
    );
    tabs.before
        .push(Part::new(Share::ONE, Tree::Leaf(Pane::Notes)));
    let mut home = Node::of(
        Axis::Across,
        Fit::Fits,
        Part::new(Share::ONE, Tree::Node(tabs)),
    );
    home.after
        .push(Part::new(Share::ONE, Tree::Leaf(Pane::Note(7))));
    Tiles::new(home, Policy::default()).expect("tabs and a page are a well-formed home")
}

fn print(tiles: &Tiles<Pane>) -> String {
    format!("{:?}", tiles.focused())
}

fn painted(tiles: &Tiles<Pane>, shares: &Shares<Kind>, w: u32) -> tileshost::Drawing<String> {
    let way = Way {
        measures: MEASURES,
        print: &print,
        behind: None,
        kept: 0,
    };
    let room = Viewport {
        w: Px(w),
        h: Px(800),
    };
    draw(tiles, shares, room, &way).drawing
}

fn keys_of(tiles: &Tiles<Pane>) -> Vec<u64> {
    let mut keys: Vec<u64> = tiles
        .root()
        .parts()
        .flat_map(|p| p.tree.leaves())
        .map(|l| l.id().key())
        .collect();
    keys.sort_unstable();
    keys
}

#[derive(Debug, Clone)]
enum Step {
    Open(u32),
    List,
    Hold,
    Release,
}

fn steps() -> impl Strategy<Value = Vec<Step>> {
    prop::collection::vec(
        prop_oneof![
            (0..4u32).prop_map(Step::Open),
            Just(Step::Hold),
            Just(Step::Release),
        ],
        0..8,
    )
}

fn follow(tiles: Tiles<Pane>, steps: &[Step]) -> Tiles<Pane> {
    steps.iter().fold(tiles, |t, s| match s {
        Step::Open(n) => act(t, Act::Open(Pane::Note(*n))),
        Step::List => act(t, Act::Open(Pane::Notes)),
        Step::Hold => act(t, Act::Hold(Pane::Outline)),
        Step::Release => act(t, Act::Release),
    })
}

proptest! {
    /// Every leaf of the tree is drawn once: a tile, or one of those behind.
    #[test]
    fn every_leaf_is_drawn_once(steps in steps(), w in 300u32..1700) {
        let tiles = follow(start(), &steps);
        let drawing = painted(&tiles, &Shares::default(), w);
        let mut seen: Vec<u64> = drawing
            .tiles
            .iter()
            .map(|t| t.key)
            .chain(drawing.behind.iter().map(|b| b.key))
            .collect();
        seen.sort_unstable();
        prop_assert_eq!(seen, keys_of(&tiles));
    }

    /// Tiles stand in the room, none over another.
    #[test]
    fn tiles_stand_apart_in_the_room(
        steps in steps(),
        home in prop_oneof![
            Just(start()),
            Just(two_workspaces(Fit::Never)),
            Just(two_workspaces(Fit::Fits)),
        ],
        w in 300u32..1700,
    ) {
        let tiles = painted(&follow(home, &steps), &Shares::default(), w).tiles;
        for (i, a) in tiles.iter().enumerate() {
            let r = a.rect;
            prop_assert!(r.x + r.w <= w && r.y + r.h <= 800, "{:?} outside {}×800", r, w);
            for b in &tiles[i + 1..] {
                let s = b.rect;
                prop_assert!(
                    r.x + r.w <= s.x || s.x + s.w <= r.x || r.y + r.h <= s.y || s.y + s.h <= r.y,
                    "{:?} over {:?}", r, s
                );
            }
        }
    }
}

/// Steps in either of two workspaces, so that one page often stands in both.
fn visits() -> impl Strategy<Value = Vec<(bool, Step)>> {
    let step = prop_oneof![
        3 => (0..2u32).prop_map(Step::Open),
        3 => Just(Step::List),
        1 => Just(Step::Hold),
        1 => Just(Step::Release),
    ];
    prop::collection::vec((any::<bool>(), step), 0..10)
}

fn visit(tiles: Tiles<Pane>, visits: &[(bool, Step)]) -> Tiles<Pane> {
    visits.iter().fold(tiles, |t, (other, step)| {
        let t = if *other {
            let next = 1 - t.root().index();
            let ids: Vec<_> = t.root().parts().map(|p| p.tree.focused().id()).collect();
            act(t, Act::Focus(ids[next]))
        } else {
            t
        };
        follow(t, std::slice::from_ref(step))
    })
}

proptest! {
    /// A crumb stands as Back exactly where it is before the drawn pages, in the workspace in focus, and either no
    /// entry behind is known or that entry has its page in focus in that workspace.
    #[test]
    fn a_crumb_stands_as_back_where_back_lands_on_it(
        now in visits(),
        then in visits(),
        kept in 0usize..10,
        elsewhere in any::<bool>(),
        home in prop_oneof![
            Just(two_workspaces(Fit::Never)),
            Just(two_workspaces(Fit::Fits)),
            Just(a_workspace_of_tabs()),
        ],
        w in 300u32..1700,
    ) {
        let tiles = visit(home.clone(), &now);
        // The entry behind shares some of the way here, or is here with the other workspace in focus.
        let before = if elsewhere {
            visit(tiles.clone(), &[(true, Step::Release)])
        } else {
            visit(visit(home, &now[..kept.min(now.len())]), &then[..then.len().min(2)])
        };
        let room = Viewport { w: Px(w), h: Px(800) };
        for behind in [None, Some(&before)] {
            let way = Way { measures: MEASURES, print: &print, behind, kept: 0 };
            let focus = tiles.root().index();
            for row in draw(&tiles, &Shares::default(), room, &way).drawing.rows {
                for crumb in row.crumbs {
                    let lands = behind.is_none_or(|b| {
                        b.root().index() == focus && b.focused().page().href() == crumb.leaf
                    });
                    match crumb.at {
                        Stands::Back => prop_assert!(lands && row.node.first() == Some(&focus)),
                        Stands::Before => prop_assert!(!lands || row.node.first() != Some(&focus)),
                        Stands::Drawn | Stands::After => {}
                    }
                }
            }
        }
    }
}

/// The stop a divider's drawing offers other than the one it stands at.
fn other_stop(drawing: &tileshost::Drawing<String>) -> Option<(u64, u64, [u32; 2])> {
    let line = drawing.dividers.iter().find(|l| l.stops.len() > 1)?;
    let stop = line.stops.get(usize::from(line.now == 0))?;
    Some((line.before, line.after, stop.shares))
}

#[test]
fn a_resize_outlasts_the_pinned_leaf_docking_and_leaving() {
    let tiles = act(start(), Act::Open(Pane::Note(1)));
    let mut shares = Shares::default();
    let before = painted(&tiles, &shares, 1280);
    let (b, a, weights) = other_stop(&before).expect("the list and the note have a divider");
    shares.set(&tiles, b, a, weights);
    let set = painted(&tiles, &shares, 1280);
    assert_ne!(
        set.dividers.first().map(|l| l.now),
        before.dividers.first().map(|l| l.now)
    );

    let docked = act(tiles.clone(), Act::Hold(Pane::Outline));
    let with = painted(&docked, &shares, 1280);
    assert!(matches!(with.pinned, Pinned::Drawn { .. }));
    let first = |d: &tileshost::Drawing<String>| d.dividers.first().map(|l| l.now);
    assert_eq!(first(&with), first(&set));

    let released = act(docked, Act::Release);
    assert_eq!(first(&painted(&released, &shares, 1280)), first(&set));
}

#[test]
fn a_resize_the_policy_does_not_offer_changes_nothing() {
    let tiles = act(start(), Act::Open(Pane::Note(1)));
    let drawing = painted(&tiles, &Shares::default(), 1280);
    let line = drawing.dividers.first().expect("a divider");
    let mut shares = Shares::default();
    shares.set(&tiles, line.before, line.after, [250, 1]);
    shares.set(&tiles, line.before, u64::MAX, [1, 1]);
    assert_eq!(painted(&tiles, &shares, 1280), drawing);
}
