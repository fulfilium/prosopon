//! A notes reader on one desktop: the list of notes with the note opened from it, and an outline,
//! which is another application, in a window beside. It has no address, so it implements `Page` and
//! `Home` alone. Run it with `cargo run -p tiles --example notes`; `cargo test -p tiles` runs it too.

use tiles::{
    Act, At, Desktop, Home, Measures, Page, Picture, Px, Shape, Share, Side, Size, act, load,
    picture, save, spot,
};

#[derive(Debug, Clone, PartialEq, Eq)]
enum Screen {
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

impl Page for Screen {
    type Kind = Kind;

    fn kind(&self) -> Kind {
        match self {
            Screen::Notes => Kind::Notes,
            Screen::Note(_) => Kind::Note,
            Screen::Outline => Kind::Outline,
        }
    }

    fn shape(&self) -> Shape {
        let least = match self {
            Screen::Notes | Screen::Outline => 240,
            Screen::Note(_) => 420,
        };
        Shape::Flows { least: Px(least) }
    }

    fn share(&self) -> Share {
        match self {
            Screen::Note(_) => Share::TWO,
            Screen::Notes | Screen::Outline => Share::ONE,
        }
    }
}

impl Home for Screen {
    /// A note is opened from the list, and nothing opens the list or the outline, so each of those
    /// two is an application.
    fn home(&self) -> Screen {
        match self {
            Screen::Note(_) => Screen::Notes,
            Screen::Notes | Screen::Outline => self.clone(),
        }
    }
}

const WIDE: Size = Size {
    w: Px(1600),
    h: Px(800),
};
const NARROW: Size = Size {
    w: Px(390),
    h: Px(700),
};

const M: Measures = Measures {
    divider: Px(16),
    bar: Px(24),
    names: Px(44),
    easy: Size {
        w: Px(340),
        h: Px(380),
    },
    tight: Size {
        w: Px(210),
        h: Px(150),
    },
    tall: Px(230),
};

fn main() {
    let desktop = Desktop::new(&Screen::Notes);
    // A note pressed in the list opens around it, in the same window.
    let desktop = go(desktop, Screen::Notes, Screen::Note(1));
    // Nothing leads from the note to the outline, so that is a mention and gets a window.
    let desktop = go(desktop, Screen::Note(1), Screen::Outline);
    // A name over the note leads to its window, and the next note takes its place there.
    let desktop = go(desktop, Screen::Note(1), Screen::Notes);
    let desktop = go(desktop, Screen::Notes, Screen::Note(2));

    let wide = picture(&desktop, WIDE, &M);
    let narrow = picture(&desktop, NARROW, &M);
    show(&wide);
    show(&narrow);
    assert_eq!(
        drawn(&wide),
        [&Screen::Notes, &Screen::Note(2), &Screen::Outline]
    );
    // Narrow: the note in focus alone. The names over it say where the list is.
    assert_eq!(drawn(&narrow), [&Screen::Note(2)]);
    let names: Vec<At> = narrow.windows[0].names.iter().map(|n| n.at).collect();
    assert_eq!(names, [At::Waits, At::Focus]);
    assert_eq!(narrow.out, [Screen::Notes, Screen::Outline]);

    // The outline put at the left of the notes stands there.
    let put = Act::Put {
        page: Screen::Outline,
        beside: Screen::Notes,
        side: Side::First,
    };
    let desktop = act(desktop, put);
    let left = picture(&desktop, WIDE, &M);
    assert_eq!(
        drawn(&left),
        [&Screen::Outline, &Screen::Notes, &Screen::Note(2)]
    );
    // Kept as plain data, it loads back as itself.
    assert_eq!(load(save(&desktop)), Ok(desktop));
}

/// `to`, pressed in `from` on the wide desktop.
fn go(desktop: Desktop<Screen>, from: Screen, to: Screen) -> Desktop<Screen> {
    let spot = spot(&desktop, &from, WIDE, &M);
    act(desktop, Act::Go { from, to, spot })
}

fn drawn(picture: &Picture<Screen>) -> Vec<&Screen> {
    let pages = picture.windows.iter().flat_map(|w| &w.pages);
    pages.map(|p| &p.page).collect()
}

#[test]
fn the_desktop_is_drawn_as_main_says() {
    main();
}

fn show(picture: &Picture<Screen>) {
    println!("{} window(s):", picture.windows.len());
    for window in &picture.windows {
        let names = window
            .names
            .iter()
            .map(|n| format!("{:?} {:?}", n.page, n.at));
        println!("  names: {}", names.collect::<Vec<_>>().join(", "));
        for page in &window.pages {
            let r = page.rect;
            println!(
                "  {:?} at ({}, {}), {} by {}",
                page.page, r.x.0, r.y.0, r.w.0, r.h.0
            );
        }
    }
    for line in &picture.lines {
        println!(
            "  a line {:?} at {}, {:?}",
            line.axis, line.at.0, line.drawn
        );
    }
}
