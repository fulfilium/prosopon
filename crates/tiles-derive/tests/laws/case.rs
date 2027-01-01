//! A case of `Screen` on a whole desktop, on an act and on a picture: the case on each page of it. Only the laws need it,
//! so it is here and not in `tiles`.

use std::ops::Range;

use serde_json::{Value, json};
use tiles::{
    Act, Application, Axis, Between, Desktop, Drawn, Name, Picture, Placed, Pull, Px, Rect, Room,
    Shown, Slide, Spot, load, save,
};

use crate::sides::{Screen, Side};

/// The fields of a desktop are its own, so the case is put on the pages and the kinds of what is kept of it.
pub fn desktop_of<A: Side>(d: &Desktop<A>) -> Desktop<Screen> {
    // A page is kept as its address, which in the sum begins with the application's name; a kind, as the case of one.
    let page = |of: &mut Value| {
        let address = of.as_str().expect("an address");
        *of = json!(format!("/{}{address}", A::NAME));
    };
    let kind = |of: &mut Value| *of = json!({ A::CASE: of.take() });
    let all = |list: &mut Value, keys: &[&str], on: &dyn Fn(&mut Value)| {
        for entry in list.as_array_mut().expect("a list") {
            for key in keys {
                on(&mut entry[*key]);
            }
        }
    };
    let mut kept = serde_json::to_value(save(d)).expect("plain data");
    page(&mut kept["here"]["at"]);
    all(&mut kept["left"], &["at"], &page);
    all(&mut kept["points"], &["to"], &page);
    all(&mut kept["habits"], &["first", "second"], &kind);
    load(serde_json::from_value(kept).expect("the same form")).expect("the same desktop")
}

fn between<P>(line: Between<P>, i: &impl Fn(P) -> Screen) -> Between<Screen> {
    match line {
        Between::Windows { first, second } => Between::Windows {
            first: i(first),
            second: i(second),
        },
        Between::Pages {
            axis,
            first,
            second,
        } => Between::Pages {
            axis,
            first: i(first),
            second: i(second),
        },
    }
}

pub fn act_of<P>(act: Act<P>, i: &impl Fn(P) -> Screen) -> Act<Screen> {
    let spot = |Spot { half, line, room }: Spot<P>| Spot {
        half: i(half),
        line,
        room: match room {
            Room::Enough => Room::Enough,
            Room::LetsGo(page) => Room::LetsGo(i(page)),
        },
    };
    match act {
        Act::Go { from, to, spot: at } => Act::Go {
            from: i(from),
            to: i(to),
            spot: spot(at),
        },
        Act::Open { page, spot: at } => Act::Open {
            page: i(page),
            spot: spot(at),
        },
        Act::TakeOut { page, spot: at } => Act::TakeOut {
            page: i(page),
            spot: spot(at),
        },
        Act::Turn { from, to } => Act::Turn {
            from: i(from),
            to: i(to),
        },
        Act::Close(page) => Act::Close(i(page)),
        Act::Gone(page) => Act::Gone(i(page)),
        Act::Slide(Slide { line, to, still }) => Act::Slide(Slide {
            line: between(line, i),
            to,
            still: still
                .into_iter()
                .map(|(line, place)| (between(line, i), place))
                .collect(),
        }),
        Act::Swap(one, two) => Act::Swap(i(one), i(two)),
        Act::Put { page, beside, side } => Act::Put {
            page: i(page),
            beside: i(beside),
            side,
        },
    }
}

/// A line of a picture, and what a pull at it does, which is all that its private fields are for.
#[derive(Debug, PartialEq)]
pub struct Seen {
    rect: Rect,
    axis: Axis,
    line: Between<Screen>,
    drawn: Drawn,
    at: Px,
    range: Range<Px>,
    pulled: Option<Act<Screen>>,
}

/// A picture with `i` on each page.
pub fn seen<P: tiles::Home>(
    picture: Picture<P>,
    pull: Pull,
    i: &impl Fn(P) -> Screen,
) -> (Vec<Shown<Screen>>, Vec<Seen>, Vec<Screen>) {
    let Picture {
        windows,
        lines,
        out,
    } = picture;
    let shown = |w: Shown<P>| Shown {
        rect: w.rect,
        over: w.over,
        names: (w.names.into_iter())
            .map(|Name { page, at }| Name { page: i(page), at })
            .collect(),
        pages: (w.pages.into_iter())
            .map(|Placed { page, rect, fill }| Placed {
                page: i(page),
                rect,
                fill,
            })
            .collect(),
        close: w.close.map(i),
    };
    let lines = lines.into_iter().map(|line| Seen {
        pulled: line.pulled(pull).map(|act| act_of(act, i)),
        rect: line.rect,
        axis: line.axis,
        line: between(line.line, i),
        drawn: line.drawn,
        at: line.at,
        range: line.range,
    });
    (
        windows.into_iter().map(shown).collect(),
        lines.collect(),
        out.into_iter().map(i).collect(),
    )
}
