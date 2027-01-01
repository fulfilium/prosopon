//! Random desktops: what random presses make of one page, each press taken from the picture at a
//! random size as a person would take it.

use proptest::prelude::*;
use serde_json::{Value, json};
use tiles::{Act, Desktop, Measures, Picture, Pull, Px, Side, Size, act, picture, save, spot};

use super::page::{M, PHONE, Pg, WIDE, World, pages, size};

pub type Desk = Desktop<Pg>;

/// What a person means; numbers count round what is there.
#[derive(Debug, Clone)]
pub enum Press<P> {
    Go(usize, P),
    /// A name over the window of a page.
    Name(usize, usize),
    Open(P),
    TakeOut(usize),
    Turn(usize, P),
    Close(usize),
    Gone(usize),
    Line(usize, Pull),
    Swap(usize, usize),
    Put(usize, usize, Side),
}

pub fn side() -> impl Strategy<Value = Side> {
    prop_oneof![Just(Side::First), Just(Side::Second)]
}

pub fn pull() -> impl Strategy<Value = Pull> {
    prop_oneof![
        6 => (0u32..1300).prop_map(|x| Pull::To(Px(x))),
        1 => Just(Pull::Back),
        1 => Just(Pull::On),
        1 => Just(Pull::Start),
        1 => Just(Pull::End),
        2 => Just(Pull::Round),
        2 => side().prop_map(Pull::Off),
    ]
}

pub fn sizes() -> impl Strategy<Value = Size> {
    prop_oneof![
        3 => Just(WIDE),
        3 => Just(PHONE),
        2 => (200u32..2600, 200u32..1500).prop_map(|(w, h)| size(w, h)),
        1 => (0u32..300, 0u32..300).prop_map(|(w, h)| size(w, h)),
        1 => Just(size(u32::MAX, u32::MAX)),
    ]
}

pub fn measures() -> impl Strategy<Value = Measures> {
    prop_oneof![
        4 => Just(M),
        1 => Just(Measures {
            divider: Px(0),
            bar: Px(0),
            names: Px(0),
            easy: size(0, 0),
            tight: M.tight,
            tall: Px(0),
        }),
    ]
}

pub fn presses<P: World>() -> impl Strategy<Value = Press<P>> {
    let n = || 0usize..40;
    prop_oneof![
        8 => (n(), P::pages()).prop_map(|(from, to)| Press::Go(from, to)),
        2 => (n(), n()).prop_map(|(from, name)| Press::Name(from, name)),
        3 => P::pages().prop_map(Press::Open),
        4 => n().prop_map(Press::TakeOut),
        3 => (n(), P::pages()).prop_map(|(from, to)| Press::Turn(from, to)),
        2 => n().prop_map(Press::Close),
        1 => n().prop_map(Press::Gone),
        5 => (n(), pull()).prop_map(|(line, pull)| Press::Line(line, pull)),
        1 => (n(), n()).prop_map(|(a, b)| Press::Swap(a, b)),
        1 => (n(), n(), side()).prop_map(|(a, b, side)| Press::Put(a, b, side)),
    ]
}

/// The act of `press` on what stands in `d` and is seen at `size`; `None` where a line is there now.
pub fn meant<P: World>(
    d: &Desktop<P>,
    press: &Press<P>,
    size: Size,
    m: &Measures,
) -> Option<Act<P>> {
    let seen = picture(d, size, m);
    let open: Vec<P> = seen.open().copied().collect();
    let page = |k: &usize| open[k % open.len()];
    let near = |from: &P| spot(d, from, size, m);
    Some(match press {
        Press::Go(from, to) => Act::Go {
            from: page(from),
            to: *to,
            spot: near(&page(from)),
        },
        Press::Name(from, name) => {
            let from = page(from);
            let names = d.around(&from).last().expect("it is open").way();
            Act::Go {
                from,
                to: names[name % names.len()],
                spot: near(&from),
            }
        }
        Press::Open(page) => Act::Open {
            page: *page,
            spot: near(d.focused()),
        },
        Press::TakeOut(k) => Act::TakeOut {
            page: page(k),
            spot: near(&page(k)),
        },
        // A page turns to one of its list, so what was drawn is a list or the page of one.
        Press::Turn(from, to) => {
            let of = open
                .iter()
                .filter(|p| **p == to.home() || p.home() == to.home());
            let of: Vec<&P> = of.collect();
            Act::Turn {
                from: **of.get(from % of.len().max(1))?,
                to: *to,
            }
        }
        Press::Close(k) => Act::Close(page(k)),
        Press::Gone(k) => Act::Gone(page(k)),
        Press::Line(k, pull) => {
            let line = seen.lines.get(k % seen.lines.len().max(1))?;
            line.pulled(*pull)?
        }
        Press::Swap(a, b) => Act::Swap(page(a), page(b)),
        Press::Put(a, b, half) => Act::Put {
            page: page(a),
            beside: page(b),
            side: *half,
        },
    })
}

/// `d` after `press`.
pub fn pressed<P: World>(d: Desktop<P>, press: &Press<P>, size: Size, m: &Measures) -> Desktop<P> {
    match meant(&d, press, size, m) {
        Some(did) => act(d, did),
        None => d,
    }
}

/// A desktop of `P`, a size and measures.
pub fn desks_of<P: World>() -> impl Strategy<Value = (Desktop<P>, Size, Measures)> {
    let turned = || prop::option::weighted(0.1, sizes());
    let walk = prop::collection::vec((presses(), turned()), 0..24);
    (P::pages(), sizes(), measures(), walk).prop_map(|(start, size, m, walk)| {
        let mut at = size;
        let mut d = Desktop::new(&start);
        for (press, turned) in walk {
            at = turned.unwrap_or(at);
            d = pressed(d, &press, at, &m);
        }
        (d, size, m)
    })
}

/// A desktop of the note's world, a size and measures.
pub fn desks() -> impl Strategy<Value = (Desk, Size, Measures)> {
    desks_of()
}

/// A press that opens a window, where what it leads to does not stand.
pub fn opens() -> impl Strategy<Value = Press<Pg>> {
    let n = || 0usize..40;
    prop_oneof![
        6 => (n(), pages()).prop_map(|(from, to)| Press::Go(from, to)),
        1 => pages().prop_map(Press::Open),
        1 => n().prop_map(Press::TakeOut),
    ]
}

prop_compose! {
    /// A desktop on which a person opened one thing after another, so that many windows wait.
    pub fn crowds()(
        (d, size, m) in desks(),
        walk in prop::collection::vec(opens(), 12..30),
    ) -> (Desk, Size, Measures) {
        (walk.iter().fold(d, |d, press| pressed(d, press, size, &m)), size, m)
    }
}

/// The windows with their open pages, as they stand beside each other, and each line.
pub fn forest(d: &Desk) -> Value {
    let windows: Vec<Vec<Pg>> = d.windows().map(|at| d.around(at)).collect();
    with_pages(&kept(d)["tree"], &windows)
}

fn with_pages(tree: &Value, windows: &[Vec<Pg>]) -> Value {
    match (&tree["Window"], &tree["Split"]) {
        (Value::Null, split) => json!([
            with_pages(&split["first"], windows),
            split["line"],
            with_pages(&split["second"], windows)
        ]),
        (rank, _) => {
            let rank = usize::try_from(rank.as_u64().expect("a rank")).expect("a rank");
            json!(windows[rank])
        }
    }
}

/// `forest` with every line that is not at its end free.
pub fn unlined(forest: &Value) -> Value {
    match forest {
        Value::Array(split) if split.len() == 3 && (split[0].is_array() && split[2].is_array()) => {
            let line = if split[1] == "End" { "End" } else { "Free" };
            json!([unlined(&split[0]), line, unlined(&split[2])])
        }
        window => window.clone(),
    }
}

/// The desktop as plain data.
pub fn kept(d: &Desk) -> Value {
    serde_json::to_value(save(d)).expect("plain data")
}

/// The first page of each window, in the order of focus.
pub fn begins(d: &Desk) -> Vec<Pg> {
    d.windows().map(|at| d.around(at)[0]).collect()
}

/// The first page of each window in sight.
pub fn sight(d: &Desk, seen: &Picture<Pg>) -> Vec<Pg> {
    let windows = seen.windows.iter();
    windows.map(|w| d.around(&w.pages[0].page)[0]).collect()
}
