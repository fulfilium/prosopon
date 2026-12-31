//! The drawing a host makes its page equal: [`draw`] takes the picture of a desktop and says, in pixels at the 16px
//! root, where each window's names, each page and each line stands.

use std::collections::HashMap;

use tiles::{Axis, Between, Desktop, Divider, Measures, Px, Rect, Side, Size};

use serde::Serialize;
use ts_rs::TS;

use crate::Dressed;
use crate::told::told;

/// What the host draws, every rectangle in the frame of the box the windows stand in. A page is named by its address,
/// and `L` is what the application adds to each.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct Drawing<L> {
    pub scroll: Scroller,
    /// The windows in sight.
    pub windows: Vec<Window<L>>,
    pub lines: Vec<Line>,
    /// Every page that is open and where it stands, those in sight first: what marks an application or a thing as open.
    pub open: Vec<Name<L>>,
    /// The pages that are open and not drawn, those of the window left last first.
    pub out: Vec<Out<L>>,
    /// How many of them a host keeps running at most.
    #[ts(type = "number")]
    pub keep: usize,
}

/// One page alone scrolls the document; pages drawn together, or beside a line, each scroll themselves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
pub enum Scroller {
    Document,
    Tiles,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct Window<L> {
    /// The page where it begins, which no other window has and no move of the focus changes.
    pub key: String,
    /// Where its names stand.
    pub over: Area,
    /// The way from the application to its deepest page.
    pub names: Vec<Name<L>>,
    pub pages: Vec<Drawn<L>>,
    /// The page that a press of × closes; the only window has none.
    pub close: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct Name<L> {
    pub page: String,
    pub leaf: L,
    pub at: At,
}

/// Where the page of a name is, as `tiles::At` has it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, prodrome_json::FromJson, TS)]
pub enum At {
    /// Over the page where the window begins: not open in it.
    Over,
    /// Open, and not drawn.
    Waits,
    Drawn,
    /// Drawn, and the page in focus.
    Focus,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct Drawn<L> {
    pub page: String,
    /// The text it is a part of: two pages of one text are one running page.
    pub text: String,
    pub leaf: L,
    pub rect: Area,
    /// Where the page stands in `rect`: all of it, or a paged one's centred page.
    pub fill: Area,
}

/// An open page that is not drawn.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct Out<L> {
    pub page: String,
    pub text: String,
    pub leaf: L,
}

/// A rectangle in pixels at the 16px root.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
pub struct Area {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

/// A line between two windows or two pages, or the grey bar of one at its end.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct Line {
    /// Its name in this drawing and in the next ones, which a `Touch` gives back. The bar of a window that waits is drawn
    /// in each window at that edge, each with a name of its own.
    pub key: String,
    pub rect: Area,
    pub axis: Along,
    pub stands: Stands,
    pub held: Held,
    /// Where it is, along its axis, and the first and the last place it can be at.
    pub at: u32,
    pub from: u32,
    pub to: u32,
    /// Where it is, in words.
    pub told: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
pub enum Along {
    Across,
    Down,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
pub enum Stands {
    /// Both sides are in sight.
    Between,
    /// It is a grey bar, and what is before it waits.
    AtStart,
    /// It is a grey bar, and what is after it waits.
    AtEnd,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
pub enum Held {
    Free,
    /// A person has it under a finger.
    Held,
}

/// What the application chooses for every drawing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rules {
    pub measures: Measures,
    /// The side of a tap target, which a line's handle is.
    pub tap: Px,
    /// How many pages that are not drawn keep running.
    pub keep: usize,
}

/// Which line this is, whichever pages of its windows have the focus: `tiles::Between` names a window by its page in
/// focus, and this by the page where it begins.
pub(crate) fn named<P: Dressed>(line: &Between<P>, desktop: &Desktop<P>) -> String {
    let begin = |page: &P| {
        let around = desktop.around(page);
        around.first().unwrap_or(page).print()
    };
    match line {
        Between::Windows { first, second } => format!("windows {} {}", begin(first), begin(second)),
        Between::Pages { first, second, .. } => {
            format!("pages {} {}", first.print(), second.print())
        }
    }
}

/// Each line with its `Line::key`.
pub(crate) fn keyed<P: Dressed>(
    lines: Vec<Divider<P>>,
    desktop: &Desktop<P>,
) -> impl Iterator<Item = (String, Divider<P>)> {
    let mut seen = HashMap::<String, u32>::new();
    lines.into_iter().map(move |line| {
        let name = named(&line.line, desktop);
        let copy = seen.entry(name.clone()).or_default();
        *copy += 1;
        (format!("{name} {copy}"), line)
    })
}

/// `desktop` as `size` draws it, with the line named `held` under a finger.
#[must_use]
pub(crate) fn draw<P: Dressed>(
    desktop: &Desktop<P>,
    size: Size,
    rules: &Rules,
    held: Option<&str>,
) -> Drawing<P::Leaf> {
    let picture = tiles::picture(desktop, size, &rules.measures);
    let name = |page: &P, at| Name {
        page: page.print(),
        leaf: page.leaf(),
        at,
    };
    let drawn = picture.windows.iter().flat_map(|w| &w.pages);
    let open = drawn.map(|p| {
        let focus = p.page == *desktop.focused();
        name(&p.page, if focus { At::Focus } else { At::Drawn })
    });
    let alone = picture.lines.is_empty() && open.clone().count() == 1;
    Drawing {
        scroll: if alone {
            Scroller::Document
        } else {
            Scroller::Tiles
        },
        open: open
            .chain(picture.out.iter().map(|page| name(page, At::Waits)))
            .collect(),
        out: picture
            .out
            .iter()
            .map(|page| Out {
                page: page.print(),
                text: page.text().print(),
                leaf: page.leaf(),
            })
            .collect(),
        keep: rules.keep,
        windows: picture
            .windows
            .into_iter()
            .filter_map(|w| {
                let first = &w.pages.first()?.page;
                let begin = desktop.around(first).into_iter().next()?;
                Some(Window {
                    key: begin.print(),
                    over: area(w.over),
                    names: w.names.iter().map(|n| name(&n.page, at(n.at))).collect(),
                    pages: w.pages.iter().map(page).collect(),
                    close: w.close.map(|page| page.print()),
                })
            })
            .collect(),
        lines: keyed(picture.lines, desktop)
            .map(|(key, d)| {
                let held = held == Some(named(&d.line, desktop).as_str());
                line(key, &d, size, if held { Held::Held } else { Held::Free })
            })
            .collect(),
    }
}

fn at(at: tiles::At) -> At {
    match at {
        tiles::At::Over => At::Over,
        tiles::At::Waits => At::Waits,
        tiles::At::Drawn => At::Drawn,
        tiles::At::Focus => At::Focus,
    }
}

fn page<P: Dressed>(placed: &tiles::Placed<P>) -> Drawn<P::Leaf> {
    Drawn {
        page: placed.page.print(),
        text: placed.page.text().print(),
        leaf: placed.page.leaf(),
        rect: area(placed.rect),
        fill: area(placed.fill),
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

fn line<P>(key: String, d: &Divider<P>, size: Size, held: Held) -> Line {
    let (axis, whole) = match d.axis {
        Axis::Across => (Along::Across, size.w),
        Axis::Down => (Along::Down, size.h),
    };
    Line {
        key,
        rect: area(d.rect),
        axis,
        stands: match d.drawn {
            tiles::Drawn::Between => Stands::Between,
            tiles::Drawn::Waits(Side::First) => Stands::AtStart,
            tiles::Drawn::Waits(Side::Second) => Stands::AtEnd,
        },
        held,
        at: d.at.0,
        // At its end it stands outside the places at which both sides are in sight.
        from: d.range.start.min(d.at).0,
        to: d.range.end.max(d.at).0,
        told: told(d.axis, d.drawn, d.at, whole),
    }
}
