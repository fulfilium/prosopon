//! The drawing a host makes the page equal: [`draw`] arranges the desk for a room and says, in
//! pixels at the 16px root, where each tile, crumb row and divider stands.

use prodrome_json::FromJson;
use serde::{Deserialize, Serialize};
use tiles::{Act, Axis, Desk, Measures, Page, Px, Rect, Viewport};
use ts_rs::TS;

use crate::Dressed;
use crate::told::told;

/// What the host draws, every rectangle in the room's frame: the box the tiles stand in, under
/// the window's chrome and its bar. `L` is what the application adds to each leaf.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct Drawing<L> {
    pub scroll: Scroller,
    pub tiles: Vec<Drawn<L>>,
    /// Every other leaf of the desk, those on a pane first, then those of the paths no pane shows. A
    /// host keeps a page it runs while its leaf is here.
    pub behind: Vec<Undrawn<L>>,
    /// How many of them a host keeps running at most.
    #[ts(type = "number")]
    pub keep: usize,
    pub rows: Vec<Crumbs<L>>,
    pub dividers: Vec<Line>,
    /// Each application of `Way::apps`, in its order, and what a press of its name does.
    pub apps: Vec<App<L>>,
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
    /// At the head of a pane, what closes that pane. A desk of one pane has none.
    pub closes: Option<Closes<L>>,
}

/// What closes a pane.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct Closes<L> {
    /// The first page of the application whose pane it is.
    pub app: L,
    /// The address of the desk without the pane (`tiles::Act::Leave`).
    pub to: String,
}

/// A leaf the desk holds that is not drawn.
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

/// A row's crumbs; `node` names the row by each pane's index from the outermost row down.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct Crumbs<L> {
    #[ts(type = "number[]")]
    pub node: Vec<usize>,
    pub rect: Area,
    /// Every pane or page of the row, in its order.
    pub crumbs: Vec<Crumb<L>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct Crumb<L> {
    /// What names it: the page, or the application of a pane.
    pub leaf: L,
    /// The address of the desk with that page, or the pane's page in focus, in focus: a press closes no page.
    pub to: String,
    pub at: At,
}

/// Where a crumb's pane or page stands against the drawn ones.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
pub enum At {
    Before,
    Drawn,
    After,
}

/// An application a person can open, by its first page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct App<L> {
    pub leaf: L,
    /// The address of the desk with the application open (`tiles::Act::Open`).
    pub to: String,
    pub stands: Stands,
}

/// What a press of an application's name does, as `tiles::Stands` has it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, FromJson, TS)]
#[serde(tag = "type")]
pub enum Stands {
    /// Its pane has the focus: nothing.
    Focused,
    /// Its pane is drawn, and takes the focus.
    Drawn,
    /// Its pane is on the desk and not drawn; it comes into view.
    Behind,
    /// On no pane: the pane in focus shows it. `beside` is the address of the desk with a pane of its
    /// own after that one, where both are drawn (`tiles::Act::Beside`).
    Fits { beside: String },
    /// On no pane: the pane in focus shows it. There is no room beside that one.
    Away,
}

/// A divider between two drawn panes or pages of the row at `node`, named by the tiles either side.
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

/// What the application says of this drawing beside its desk.
pub struct Way<'a, P: Page> {
    pub measures: Measures,
    /// A desk's address, as the application writes it.
    pub print: &'a dyn Fn(&Desk<P>) -> String,
    /// The applications a person can open, each by its first page, in the order of their buttons.
    pub apps: &'a [P],
    /// Pages the application keeps running beside the most a path holds.
    pub kept: usize,
}

/// `desk` after a person did `pull` with the divider between the tiles keyed `line`, as `room`
/// draws it; the same desk where it draws none there or the line stays where it is. A host draws
/// this at each move of a drag, from the desk the drag began in, and keeps it when the line is let
/// go.
#[must_use]
pub fn pull<P: Dressed>(
    desk: &Desk<P>,
    room: Viewport,
    m: &Measures,
    line: (u64, u64),
    pull: Pull,
) -> Desk<P> {
    let dividers = tiles::arrange(desk, room, m).dividers;
    let divider = dividers
        .iter()
        .find(|d| (d.before.key(), d.after.key()) == line);
    let act = divider.and_then(|d| {
        d.pulled(match pull {
            Pull::To { at } => tiles::Pull::To(Px(at.max(0).unsigned_abs())),
            Pull::Back => tiles::Pull::Back,
            Pull::On => tiles::Pull::On,
            Pull::Start => tiles::Pull::Start,
            Pull::End => tiles::Pull::End,
            Pull::Round => tiles::Pull::Round,
        })
    });
    act.map_or_else(|| desk.clone(), |act| tiles::act(desk.clone(), act))
}

/// `desk` as the room draws it.
#[must_use]
pub fn draw<P: Dressed>(desk: &Desk<P>, room: Viewport, way: &Way<'_, P>) -> Drawing<P::Leaf> {
    let arranged = tiles::arrange(desk, room, &way.measures);
    let drawn: Vec<tiles::Id> = arranged.tiles.iter().map(|t| t.id).collect();
    let after = |act| (way.print)(&tiles::act(desk.clone(), act));
    let to = |id| after(Act::Focus(id));
    Drawing {
        scroll: if drawn.len() == 1 {
            Scroller::Document
        } else {
            Scroller::Tiles
        },
        behind: desk
            .leaves()
            .filter(|l| !drawn.contains(&l.id()))
            .map(|l| Undrawn {
                key: l.id().key(),
                leaf: l.page().leaf(),
            })
            .collect(),
        keep: way.kept + 1 + usize::from(desk.policy().more().get()),
        tiles: arranged
            .tiles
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
                closes: t.closes.map(|app| Closes {
                    app: app.leaf(),
                    to: after(Act::Leave(t.id)),
                }),
            })
            .collect(),
        rows: arranged.rows.into_iter().map(|r| crumbs(r, &to)).collect(),
        dividers: arranged
            .dividers
            .into_iter()
            .map(|d| line(d, room))
            .collect(),
        apps: way
            .apps
            .iter()
            .map(|app| App {
                leaf: app.leaf(),
                to: after(Act::Open(app.clone())),
                stands: match tiles::stands(desk, app, room, &way.measures) {
                    tiles::Stands::Focused => Stands::Focused,
                    tiles::Stands::Drawn => Stands::Drawn,
                    tiles::Stands::Behind => Stands::Behind,
                    tiles::Stands::Fits => Stands::Fits {
                        beside: after(Act::Beside(app.clone())),
                    },
                    tiles::Stands::Away => Stands::Away,
                },
            })
            .collect(),
    }
}

fn area(r: Rect) -> Area {
    Area {
        x: r.x.0,
        y: r.y.0,
        w: r.w.0,
        h: r.h.0,
    }
}

/// A crumb row as the host draws it.
fn crumbs<P: Dressed>(row: tiles::Row<P>, to: &dyn Fn(tiles::Id) -> String) -> Crumbs<P::Leaf> {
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
                    tiles::At::Before => At::Before,
                    tiles::At::Drawn => At::Drawn,
                    tiles::At::After => At::After,
                },
            })
            .collect(),
        node: row.node,
    }
}

/// A divider as the host draws it.
fn line(d: tiles::Divider, room: Viewport) -> Line {
    let (axis, whole) = match d.axis {
        Axis::Across => (Along::Across, room.w),
        Axis::Down => (Along::Down, room.h),
    };
    Line {
        told: told(d.axis, d.at, whole),
        before: d.before.key(),
        after: d.after.key(),
        rect: area(d.rect),
        axis,
        at: d.at.0,
        from: d.range.start.0,
        to: d.range.end.0,
        node: d.node,
    }
}
