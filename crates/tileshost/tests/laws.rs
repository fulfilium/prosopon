//! What the host's drawing promises whatever the pages: it draws every leaf of the desk exactly once, either as a
//! tile or as one behind, a crumb's press closes no page, a pane is closed where it says it can be, and a divider is
//! pulled in the frame it is drawn in.

use proptest::prelude::*;
use tiles::{Act, Desk, Home, Leaf, Measures, Page, Policy, Px, Shape, Share, Viewport, act};
use tileshost::{App, Closes, Drawing, Dressed, Pull, Stands, Way, draw, pull};

#[derive(Debug, Clone, PartialEq, Eq)]
enum Pane {
    Items,
    Item(u32),
    Inbox,
    Message(u32),
    Outline,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    List,
    One,
}

impl Page for Pane {
    type Kind = Kind;

    fn kind(&self) -> Kind {
        match self {
            Pane::Items | Pane::Inbox | Pane::Outline => Kind::List,
            Pane::Item(_) | Pane::Message(_) => Kind::One,
        }
    }

    fn shape(&self) -> Shape {
        Shape::Flows {
            least: Px(match self.kind() {
                Kind::List => 280,
                Kind::One => 440,
            }),
        }
    }

    fn share(&self) -> Share {
        Share::ONE
    }

    fn opens(&self) -> Shape {
        Pane::Item(0).shape()
    }
}

impl Home for Pane {
    fn home(&self) -> Pane {
        match self {
            Pane::Items | Pane::Item(_) => Pane::Items,
            Pane::Inbox | Pane::Message(_) => Pane::Inbox,
            Pane::Outline => Pane::Outline,
        }
    }
}

impl Dressed for Pane {
    type Leaf = String;

    fn leaf(&self) -> String {
        format!("{self:?}")
    }
}

const MEASURES: Measures = Measures {
    divider: Px(16),
    row: Px(40),
    crumb: Px(0),
    tall: Px(320),
};

/// The most pixels one part of a line's place is in these rooms.
const PART: u32 = 2;

const APPS: [Pane; 3] = [Pane::Items, Pane::Inbox, Pane::Outline];

/// Every page of the desk, and the one in focus: what a press may not change, and what it does.
fn print(desk: &Desk<Pane>) -> String {
    format!("{:?} {}", keys(desk.leaves()), desk.focused().page().leaf())
}

fn keys<'a>(leaves: impl Iterator<Item = &'a Leaf<Pane>>) -> Vec<u64> {
    let mut keys: Vec<u64> = leaves.map(|l| l.id().key()).collect();
    keys.sort_unstable();
    keys
}

fn drawing(desk: &Desk<Pane>, room: Viewport) -> Drawing<String> {
    let way = Way {
        measures: MEASURES,
        print: &print,
        apps: &APPS,
        kept: 0,
    };
    draw(desk, room, &way)
}

fn pages() -> impl Strategy<Value = Pane> {
    prop_oneof![
        Just(Pane::Items),
        (0..3u32).prop_map(Pane::Item),
        Just(Pane::Inbox),
        (0..3u32).prop_map(Pane::Message),
        Just(Pane::Outline),
    ]
}

fn desks() -> impl Strategy<Value = Desk<Pane>> {
    let step = prop_oneof![
        3 => pages().prop_map(Act::Link),
        2 => pages().prop_map(Act::Open),
        2 => pages().prop_map(Act::Beside),
        1 => Just(Act::Close),
    ];
    prop::collection::vec(step, 0..10).prop_map(|steps| {
        steps
            .into_iter()
            .fold(Desk::new(&Pane::Items, Policy::default()), act)
    })
}

fn rooms() -> impl Strategy<Value = Viewport> {
    (300u32..1700, 300u32..1700).prop_map(|(w, h)| Viewport { w: Px(w), h: Px(h) })
}

proptest! {
    /// Every leaf of the desk is drawn once, those of the paths no pane shows too: a tile, or one of those behind.
    #[test]
    fn every_leaf_is_drawn_once(desk in desks(), room in rooms()) {
        let drawing = drawing(&desk, room);
        let mut seen: Vec<u64> = drawing
            .tiles
            .iter()
            .map(|t| t.key)
            .chain(drawing.behind.iter().map(|b| b.key))
            .collect();
        seen.sort_unstable();
        prop_assert_eq!(seen, keys(desk.leaves()));
    }

    /// Tiles stand in the room, none over another.
    #[test]
    fn tiles_stand_apart_in_the_room(desk in desks(), room in rooms()) {
        let tiles = drawing(&desk, room).tiles;
        for (i, a) in tiles.iter().enumerate() {
            let r = a.rect;
            prop_assert!(r.x + r.w <= room.w.0 && r.y + r.h <= room.h.0, "{:?} outside {:?}", r, room);
            for b in &tiles[i + 1..] {
                let s = b.rect;
                prop_assert!(
                    r.x + r.w <= s.x || s.x + s.w <= r.x || r.y + r.h <= s.y || s.y + s.h <= r.y,
                    "{:?} over {:?}", r, s
                );
            }
        }
    }

    /// A crumb's press moves the focus and closes no page.
    #[test]
    fn a_crumb_closes_no_page(desk in desks(), room in rooms()) {
        let all = keys(desk.leaves());
        let presses: Vec<String> = desk.leaves().map(|l| format!("{all:?} {}", l.page().leaf())).collect();
        for crumb in drawing(&desk, room).rows.into_iter().flat_map(|r| r.crumbs) {
            prop_assert!(presses.contains(&crumb.to), "{} is none of {presses:?}", crumb.to);
        }
    }

    /// What the page writes of a pane's name and of an application, the programs in it read.
    #[test]
    fn what_a_program_is_handed_is_read_back(desk in desks(), room in rooms()) {
        let drawn = drawing(&desk, room);
        for app in &drawn.apps {
            let read = prodrome_json::from_str::<App<String>>(&serde_json::to_string(app).unwrap());
            prop_assert_eq!(read.as_ref(), Ok(app));
        }
        for closes in drawn.tiles.iter().filter_map(|p| p.closes.as_ref()) {
            let read = prodrome_json::from_str::<Closes<String>>(&serde_json::to_string(closes).unwrap());
            prop_assert_eq!(read.as_ref(), Ok(closes));
        }
    }

    /// A tile that closes its pane leaves the desk one pane fewer, and its application's name then opens it again with
    /// the pages it had.
    #[test]
    fn a_pane_closes_where_it_says(desk in desks(), room in rooms()) {
        let panes = desk.panes().paths().len();
        for tile in drawing(&desk, room).tiles {
            let Some(closes) = tile.closes else { continue };
            let id = desk.by_key(tile.key).expect("a tile is a leaf of the desk");
            let closed = act(desk.clone(), Act::Leave(id));
            prop_assert_eq!(closed.panes().paths().len() + 1, panes);
            prop_assert_eq!(keys(closed.leaves()), keys(desk.leaves()));
            prop_assert_eq!(&closes.to, &print(&closed));
            let shown = drawing(&closed, room).apps;
            let shown = shown.iter().find(|a| a.leaf == closes.app).expect("a pane is one of the applications");
            prop_assert!(matches!(shown.stands, Stands::Fits { .. } | Stands::Away), "{:?}", shown);
        }
    }

    /// Every divider is pulled in the frame it is drawn in: a key takes it to an end of its range, and a drag leaves it
    /// where it was let go or, near a notch or its start, within half the gap. A path's lines are kept as parts of the
    /// desk's width, so in a path drawn downwards one part may be 2 pixels of a high window.
    #[test]
    fn a_divider_goes_where_it_is_pulled(desk in desks(), room in rooms(), to in 0..1700i32) {
        for (i, line) in drawing(&desk, room).dividers.into_iter().enumerate() {
            let after = |by: Pull| {
                let pulled = pull(&desk, room, &MEASURES, (line.before, line.after), by);
                drawing(&pulled, room).dividers[i].at
            };
            prop_assert!(after(Pull::Start).abs_diff(line.from) <= PART);
            prop_assert!(after(Pull::End).abs_diff(line.to) <= PART);
            let let_go = to.unsigned_abs().clamp(line.from, line.to);
            let dragged = after(Pull::To { at: to });
            prop_assert!(dragged.abs_diff(let_go) <= MEASURES.divider.0 / 2 + PART);
        }
    }
}
