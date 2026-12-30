//! The drawing a host makes the page equal: [`draw`] arranges the tiles for a room and says, in
//! pixels at the 16px root, where each tile, crumb row and divider stands.

use serde::{Deserialize, Serialize};
use tiles::{Act, Arranged, At, Axis, Measures, Page, Pin, Px, Rect, Tiles, Tree, Viewport};
use ts_rs::TS;

use crate::Dressed;
use crate::told::told;

/// What the host draws, every rectangle in the room's frame: the box the tiles stand in, under
/// the window's chrome and its bar. `L` is what the application adds to each leaf.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct Drawing<L> {
    pub scroll: Scroller,
    pub tiles: Vec<Drawn<L>>,
    /// Every other leaf, in the tree's order. A host keeps a page it runs while its leaf is here.
    pub behind: Vec<Undrawn<L>>,
    /// How many of them a host keeps running at most.
    #[ts(type = "number")]
    pub keep: usize,
    pub rows: Vec<Crumbs<L>>,
    pub dividers: Vec<Line>,
    pub pinned: Pinned<L>,
}

/// A drawn tile; `key` names its element and its program across drawings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct Drawn<L> {
    #[ts(type = "number")]
    pub key: u64,
    pub leaf: L,
    pub rect: Area,
    /// Where the page stands in `rect`: all of it, or a paged leaf's centred page.
    pub fill: Area,
    pub opens: Opens,
}

/// A leaf the tree holds that is not drawn.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct Undrawn<L> {
    #[ts(type = "number")]
    pub key: u64,
    pub leaf: L,
}

/// Whether a page this tile opens is drawn beside it or over it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
pub enum Opens {
    Beside,
    Over,
}

/// A rectangle in pixels at the 16px root, from the room's top left corner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
pub struct Area {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

/// One tile alone scrolls the document; tiles drawn together each scroll themselves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
pub enum Scroller {
    Document,
    Tiles,
}

/// A row's crumbs; `node` names the row by the workspace's index and each pane's from there down.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct Crumbs<L> {
    #[ts(type = "number[]")]
    pub node: Vec<usize>,
    pub rect: Area,
    /// Every pane of the row, in its order.
    pub crumbs: Vec<Crumb<L>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct Crumb<L> {
    pub leaf: L,
    /// The address of the tree focused on the crumb's leaf.
    pub to: String,
    pub at: Stands,
}

/// Where a crumb's child stands against the drawn ones; `Back` is one before them that a press goes
/// back to. A press on `Back` adds no entry to the history, and where the host has no entry behind,
/// it puts the crumb's address in the place of the present entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
pub enum Stands {
    Before,
    Back,
    Drawn,
    After,
}

/// A divider between two drawn panes of the row at `node`, named by the tiles either side.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct Line {
    #[ts(type = "number[]")]
    pub node: Vec<usize>,
    #[ts(type = "number")]
    pub before: u64,
    #[ts(type = "number")]
    pub after: u64,
    pub rect: Area,
    pub axis: Along,
    /// Where the line is drawn, along its axis: the middle of `rect`.
    pub at: u32,
    /// The first and the last place it may be drawn at; one place where it has nowhere to go.
    pub from: u32,
    pub to: u32,
    pub told: String,
}

/// What a person does with a divider, as `tiles::Pull` has it; `at` is where a drag takes the line,
/// along its axis in the room's frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[serde(tag = "type")]
pub enum Pull {
    To { at: i32 },
    Back,
    On,
    Start,
    End,
    Round,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
pub enum Along {
    Across,
    Down,
}

/// Where the focused workspace's pinned leaf stands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "type")]
pub enum Pinned<L> {
    /// Drawn in the tile `key`; `without` is the address of the tree without it, the focus where
    /// it stood or on the page before it, and, where it stands alone in its workspace, the page it
    /// is about (else the workspace's home), which `under` names.
    Drawn {
        #[ts(type = "number")]
        key: u64,
        leaf: L,
        without: String,
        under: L,
    },
    /// Behind the drawn tiles; `to` is the address of the tree focused on it.
    Behind {
        to: String,
    },
    None,
}

/// What the application says of this drawing beside its tiles.
pub struct Way<'a, P: Page> {
    pub measures: Measures,
    /// A tree's print, as the application writes it; the host's `Act::Release` first gives the
    /// address.
    pub print: &'a dyn Fn(&Tiles<P>) -> String,
    /// The tree of the history's entry before the reader's. Where it is known, a crumb stands as
    /// `Back` if that tree is in the workspace in focus and has the crumb's page in focus; where it
    /// is not, every crumb before the drawn ones in that workspace does (`Stands::Back`).
    pub behind: Option<&'a Tiles<P>>,
    /// Pages the application keeps running beside the policy's most.
    pub kept: usize,
}

/// A drawing, and the root's crumb row, which the application draws as its bar.
pub struct Painted<P: Dressed> {
    pub drawing: Drawing<P::Leaf>,
    pub root: Option<tiles::Row<P>>,
}

/// The tiles arranged for the room, and what of them stands above it. A root of more than one
/// workspace has a crumb row, the bar, whose band stands outside the room: the arrangement is given
/// the room and that band, and a bar at its top is cut back off the rectangles.
fn arranged<P: Dressed>(tiles: &Tiles<P>, room: Viewport, m: &Measures) -> (Arranged<P>, Px) {
    let band = if tiles.root().len() > 1 { m.row } else { Px(0) };
    let whole = Viewport {
        w: room.w,
        h: room.h + band,
    };
    let arranged = tiles::arrange(tiles, whole, m);
    let bar = arranged
        .rows
        .iter()
        .find(|r| r.node.is_empty() && r.rect.y == Px(0));
    let above = bar.map_or(Px(0), |r| r.rect.h);
    (arranged, above)
}

/// `tiles` after a person did `pull` with the divider between the tiles keyed `line`, as `room`
/// draws it; the same tiles where it draws none there or the line stays where it is. A host draws
/// this at each move of a drag, from the tiles the drag began in, and keeps it when the line is let
/// go.
#[must_use]
pub fn pull<P: Dressed>(
    tiles: &Tiles<P>,
    room: Viewport,
    m: &Measures,
    line: (u64, u64),
    pull: Pull,
) -> Tiles<P> {
    let (arranged, above) = arranged(tiles, room, m);
    let divider = arranged
        .dividers
        .iter()
        .find(|d| (d.before.key(), d.after.key()) == line);
    let act = divider.and_then(|d| {
        d.pulled(match pull {
            Pull::To { at } => tiles::Pull::To(Px(at.max(0).unsigned_abs()) + down(d.axis, above)),
            Pull::Back => tiles::Pull::Back,
            Pull::On => tiles::Pull::On,
            Pull::Start => tiles::Pull::Start,
            Pull::End => tiles::Pull::End,
            Pull::Round => tiles::Pull::Round,
        })
    });
    act.map_or_else(|| tiles.clone(), |act| tiles::act(tiles.clone(), act))
}

/// How much lower than in the room's frame a length along `axis` is in the arrangement's, with
/// `above` over the room.
fn down(axis: Axis, above: Px) -> Px {
    match axis {
        Axis::Across => Px(0),
        Axis::Down => above,
    }
}

/// `tiles` as the room draws them.
#[must_use]
pub fn draw<P: Dressed>(tiles: &Tiles<P>, room: Viewport, way: &Way<'_, P>) -> Painted<P> {
    let (arranged, above) = arranged(tiles, room, &way.measures);
    let Arranged {
        tiles: placed,
        dividers,
        rows,
    } = arranged;
    let area = |r: Rect| Area {
        x: r.x.0,
        y: (r.y - above).0,
        w: r.w.0,
        h: r.h.0,
    };
    let address = |t: &Tiles<P>| (way.print)(&tiles::act(t.clone(), Act::Release));
    let focused_on = |id| address(&tiles::act(tiles.clone(), Act::Focus(id)));
    let drawn: Vec<tiles::Id> = placed.iter().map(|t| t.id).collect();
    let back = match way.behind {
        None => Back::Any,
        Some(b) if b.workspace() == tiles.workspace() => Back::On(b.focused().page()),
        Some(_) => Back::Nowhere,
    };
    let (bar, others): (Vec<_>, Vec<_>) = rows.into_iter().partition(|r| r.node.is_empty());
    let drawing = Drawing {
        scroll: if placed.len() == 1 {
            Scroller::Document
        } else {
            Scroller::Tiles
        },
        behind: tiles
            .root()
            .iter()
            .flat_map(Tree::leaves)
            .filter(|l| !drawn.contains(&l.id()))
            .map(|l| Undrawn {
                key: l.id().key(),
                leaf: l.page().leaf(),
            })
            .collect(),
        keep: way.kept + usize::from(tiles.policy().most().get()),
        pinned: pinned(tiles, &drawn, way, &address),
        tiles: placed
            .into_iter()
            .map(|t| Drawn {
                key: t.id.key(),
                leaf: t.page.leaf(),
                rect: area(t.rect),
                fill: area(t.fill),
                opens: match t.opens {
                    tiles::Opens::Beside => Opens::Beside,
                    tiles::Opens::Over => Opens::Over,
                },
            })
            .collect(),
        rows: others
            .into_iter()
            .map(|r| {
                let focus = r.node.first() == Some(&tiles.root().index());
                let back = if focus { back } else { Back::Nowhere };
                crumbs(r, &area, back, &focused_on)
            })
            .collect(),
        dividers: dividers
            .into_iter()
            .map(|d| line(d, above, room, &area))
            .collect(),
    };
    Painted {
        drawing,
        root: bar.into_iter().next(),
    }
}

/// Which crumbs of a row, of those before the drawn ones, stand as `Back`.
enum Back<'a, P> {
    /// Each: no entry behind is known.
    Any,
    /// Those of this page, which the entry behind has in focus.
    On(&'a P),
    Nowhere,
}

impl<P> Clone for Back<'_, P> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<P> Copy for Back<'_, P> {}

/// A crumb row as the host draws it.
fn crumbs<P: Dressed>(
    row: tiles::Row<P>,
    area: &dyn Fn(Rect) -> Area,
    back: Back<'_, P>,
    to: &dyn Fn(tiles::Id) -> String,
) -> Crumbs<P::Leaf> {
    Crumbs {
        rect: area(row.rect),
        crumbs: row
            .shown
            .iter()
            .chain(&row.more)
            .map(|c| Crumb {
                leaf: c.page.leaf(),
                to: to(c.to),
                at: match c.at {
                    At::Before => match back {
                        Back::Any => Stands::Back,
                        Back::On(page) if *page == c.page => Stands::Back,
                        Back::On(_) | Back::Nowhere => Stands::Before,
                    },
                    At::Drawn => Stands::Drawn,
                    At::After => Stands::After,
                },
            })
            .collect(),
        node: row.node,
    }
}

/// Where the focused workspace's pinned leaf stands in a drawing of the `drawn` leaves.
fn pinned<P: Dressed>(
    tiles: &Tiles<P>,
    drawn: &[tiles::Id],
    way: &Way<'_, P>,
    address: &dyn Fn(&Tiles<P>) -> String,
) -> Pinned<P::Leaf> {
    let leaves = tiles.root().focus.leaves();
    let Some(pin) = leaves.last().filter(|l| l.page().pin() == Pin::Pinned) else {
        return Pinned::None;
    };
    let focused = tiles.focused().id() == pin.id();
    let drawn_ = |without: String, under: &P| Pinned::Drawn {
        key: pin.id().key(),
        leaf: pin.page().leaf(),
        without,
        under: under.leaf(),
    };
    match (drawn.contains(&pin.id()), focused, leaves.len()) {
        (true, true, 1) => {
            let under = pin.page().subject().unwrap_or_else(|| tiles.workspace());
            drawn_(under.href(), &under)
        }
        (true, true, _) => {
            let closed = tiles::act(tiles.clone(), Act::Close);
            drawn_((way.print)(&closed), closed.focused().page())
        }
        (true, false, _) => drawn_(address(tiles), tiles.focused().page()),
        (false, _, _) => Pinned::Behind {
            to: (way.print)(&tiles::act(tiles.clone(), Act::Focus(pin.id()))),
        },
    }
}

/// A divider as the host draws it, in the room's frame.
fn line(d: tiles::Divider, above: Px, room: Viewport, area: &dyn Fn(Rect) -> Area) -> Line {
    let above = down(d.axis, above);
    let (axis, whole) = match d.axis {
        Axis::Across => (Along::Across, room.w),
        Axis::Down => (Along::Down, room.h),
    };
    Line {
        told: told(d.axis, d.at - above, whole),
        before: d.before.key(),
        after: d.after.key(),
        rect: area(d.rect),
        axis,
        at: (d.at - above).0,
        from: (d.range.start - above).0,
        to: (d.range.end - above).0,
        node: d.node,
    }
}
