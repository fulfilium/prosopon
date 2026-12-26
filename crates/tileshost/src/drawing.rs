//! The drawing a host makes the page equal: [`draw`] arranges the tiles for a room and says, in
//! pixels at the 16px root, where each tile, crumb row and divider stands.

use serde::Serialize;
use tiles::{Act, Arranged, At, Axis, Fit, Measures, Pin, Px, Rect, Tiles, Viewport};
use ts_rs::TS;

use crate::Dressed;
use crate::shares::Shares;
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

/// A node's crumb row, named by each child's index from the root down.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct Crumbs<L> {
    #[ts(type = "number[]")]
    pub node: Vec<usize>,
    pub rect: Area,
    /// Every child of the row's node, in its order.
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

/// A divider between two drawn children of the node at `node`, named by the tiles either side.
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
    /// Where it may stand, in order along its axis; `now` indexes the one it stands at.
    pub stops: Vec<Notch>,
    #[ts(type = "number")]
    pub now: usize,
    pub told: String,
}

/// A place a divider snaps to, and the weights either side of it there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
pub struct Notch {
    pub at: u32,
    pub shares: [u32; 2],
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
pub struct Way<'a, P> {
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

/// `tiles` as the room draws them. A root of tabs with more than one child has a crumb row, the
/// bar, whose band stands outside the room: the arrangement is given the room and that band, and a
/// bar at its top is cut back off the rectangles. A root that fits has a bar only while a child is
/// behind, so its bar is cut from the room itself.
#[must_use]
pub fn draw<P: Dressed>(
    tiles: &Tiles<P>,
    shares: &Shares<P::Kind>,
    room: Viewport,
    way: &Way<'_, P>,
) -> Painted<P> {
    let m = &way.measures;
    let shown = shares.shown(tiles);
    let band = match shown.root().fit {
        Fit::Never if shown.root().len() > 1 => m.row,
        Fit::Never | Fit::Fits => Px(0),
    };
    let Arranged {
        tiles: placed,
        dividers,
        rows,
    } = tiles::arrange(
        &shown,
        Viewport {
            w: room.w,
            h: room.h + band,
        },
        m,
    );
    let above = rows
        .iter()
        .find(|r| r.node.is_empty() && r.rect.y == Px(0))
        .map_or(Px(0), |r| r.rect.h);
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
        behind: shown
            .root()
            .parts()
            .flat_map(|p| p.tree.leaves())
            .filter(|l| !drawn.contains(&l.id()))
            .map(|l| Undrawn {
                key: l.id().key(),
                leaf: l.page().leaf(),
            })
            .collect(),
        keep: way.kept + usize::from(shown.policy().most().get()),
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
            .map(|d| line(d, above, &area))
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
    let leaves = tiles.root().focus.tree.leaves();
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

/// A divider as the host draws it, its stops in the room's frame: one across stands in the room's
/// frame already, and one down is lower by what stands above the room.
fn line(d: tiles::Divider, above: Px, area: &dyn Fn(Rect) -> Area) -> Line {
    let above = match d.axis {
        Axis::Across => Px(0),
        Axis::Down => above,
    };
    let weights = |shares: [tiles::Share; 2]| shares.map(|s| u32::from(s.weight()));
    Line {
        told: told(d.axis, d.stops.get(d.now).map(|s| weights(s.shares))),
        before: d.before.key(),
        after: d.after.key(),
        rect: area(d.rect),
        axis: match d.axis {
            Axis::Across => Along::Across,
            Axis::Down => Along::Down,
        },
        now: d.now,
        stops: d
            .stops
            .into_iter()
            .map(|s| Notch {
                at: (s.at - above).0,
                shares: weights(s.shares),
            })
            .collect(),
        node: d.node,
    }
}
