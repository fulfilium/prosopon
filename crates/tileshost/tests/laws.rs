//! What the host's drawing promises whatever the pages: it draws every leaf of the tree exactly once, either as a
//! tile or as one behind, a crumb stands as Back only where a press on it goes back, and a divider is pulled in the
//! frame it is drawn in.

use proptest::prelude::*;
use tiles::{
    Act, Measures, Page, Pin, Policy, Px, RootRow, Shape, Share, Tabs, Tiles, Tree, Viewport, act,
};
use tileshost::{Dressed, Pull, Stands, Way, draw, pull};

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
    let home = Tabs::of(Tree::Leaf(Pane::Notes));
    Tiles::new(home, Policy::default()).expect("one list is a well-formed home")
}

/// Two workspaces, so the root has a bar.
fn two_workspaces() -> Tiles<Pane> {
    let home = Tabs::new(Tree::Leaf(Pane::Notes), vec![Tree::Leaf(Pane::Note(7))], 0);
    Tiles::new(home, Policy::default()).expect("two pages are a well-formed home")
}

fn print(tiles: &Tiles<Pane>) -> String {
    format!("{:?}", tiles.focused())
}

fn painted(tiles: &Tiles<Pane>, w: u32) -> tileshost::Drawing<String> {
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
    draw(tiles, room, &way).drawing
}

fn keys_of(tiles: &Tiles<Pane>) -> Vec<u64> {
    let mut keys: Vec<u64> = tiles
        .root()
        .iter()
        .flat_map(Tree::leaves)
        .map(|l| l.id().key())
        .collect();
    keys.sort_unstable();
    keys
}

#[derive(Debug, Clone)]
enum Step {
    Open(u32),
    Below(u32),
    List,
    Hold,
    Release,
}

fn steps() -> impl Strategy<Value = Vec<Step>> {
    prop::collection::vec(
        prop_oneof![
            (0..4u32).prop_map(Step::Open),
            (0..4u32).prop_map(Step::Below),
            Just(Step::Hold),
            Just(Step::Release),
        ],
        0..8,
    )
}

fn follow(tiles: Tiles<Pane>, steps: &[Step]) -> Tiles<Pane> {
    steps.iter().fold(tiles, |t, s| match s {
        Step::Open(n) => act(t, Act::Open(Pane::Note(*n))),
        Step::Below(n) => act(t, Act::Below(Pane::Note(*n))),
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
        let drawing = painted(&tiles, w);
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
        home in prop_oneof![Just(start()), Just(two_workspaces())],
        w in 300u32..1700,
    ) {
        let tiles = painted(&follow(home, &steps), w).tiles;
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
            let ids: Vec<_> = t.root().iter().map(|w| w.focused().id()).collect();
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
        w in 300u32..1700,
    ) {
        let tiles = visit(two_workspaces(), &now);
        // The entry behind shares some of the way here, or is here with the other workspace in focus.
        let before = if elsewhere {
            visit(tiles.clone(), &[(true, Step::Release)])
        } else {
            visit(visit(two_workspaces(), &now[..kept.min(now.len())]), &then[..then.len().min(2)])
        };
        let room = Viewport { w: Px(w), h: Px(800) };
        for behind in [None, Some(&before)] {
            let way = Way { measures: MEASURES, print: &print, behind, kept: 0 };
            let focus = tiles.root().index();
            for row in draw(&tiles, room, &way).drawing.rows {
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

proptest! {
    /// Every divider is pulled in the frame it is drawn in, under a bar or not: to the ends of its range it goes
    /// exactly, and a drag leaves it where it was let go or, near a notch or its start, within half the gap.
    #[test]
    fn a_divider_goes_where_it_is_pulled(
        steps in steps(),
        bar in any::<bool>(),
        w in 300u32..1700,
        h in 300u32..1700,
        to in 0..1700i32,
    ) {
        let tiles = follow(if bar { two_workspaces() } else { start() }, &steps);
        let room = Viewport { w: Px(w), h: Px(h) };
        let way = Way { measures: MEASURES, print: &print, behind: None, kept: 0 };
        for (i, line) in draw(&tiles, room, &way).drawing.dividers.into_iter().enumerate() {
            let after = |by: Pull| {
                let pulled = pull(&tiles, room, &MEASURES, (line.before, line.after), by);
                draw(&pulled, room, &way).drawing.dividers[i].at
            };
            prop_assert_eq!(after(Pull::Start), line.from);
            prop_assert_eq!(after(Pull::End), line.to);
            let let_go = to.unsigned_abs().clamp(line.from, line.to);
            let dragged = after(Pull::To { at: to });
            prop_assert!(dragged.abs_diff(let_go) <= MEASURES.divider.0 / 2);
        }
    }
}
